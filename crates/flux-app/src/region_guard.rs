//! Per-agent, per-route country check (ADR-041, ADR-044).
//!
//! Flux checks the public IP country for each distinct outbound network route ([`RouteKey`]) used
//! by registered agents: agents sharing a route (e.g. system proxy or direct) share a single
//! network check, while an agent configured with its own proxy checks its own route independently.
//!
//! Each agent judges the route's country against its own blocked-country list (`RU` by default).
//! When an agent becomes blocked, only *that* agent's sessions, one-shot `ask` runs, and terminal
//! processes (`claude`, `agy`, …) are stopped; other agents on allowed routes keep running.
//!
//! When it checks: at startup; every 10 s while any session on that route works, every minute
//! otherwise; immediately when network interfaces change (polled every 2 s); before a new request
//! when the last allowing answer is older than 10 s ([`FRESH`]); on "Check Again". A failed check
//! is retried once after 2 s before blocking.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use gpui::{App, AppContext as _, Context, Entity, EntityId, EventEmitter, Global, Task, actions};

use flux_agent::AgentId;
use flux_agent::region::{self, Location, RouteKey};

use crate::agent_registry;
use crate::i18n::{tr, trf};
use crate::notification_center::NotificationGroup;
use crate::notifications::Notification;
use crate::settings::Settings;
use crate::workspace::Workspace;

actions!(
    region,
    [
        /// Asks the country again (the flag's popover, the banners, a notification).
        CheckCountry
    ]
);

/// An allowing answer older than this is asked again before something new goes out.
pub const FRESH: Duration = Duration::from_secs(10);
/// The periodic checks: while a session works on a route, and otherwise.
const WORKING_PACE: Duration = Duration::from_secs(10);
const IDLE_PACE: Duration = Duration::from_secs(60);
/// A failed check is tried once more after this.
const RETRY: Duration = Duration::from_secs(2);
/// How often the network's interfaces and addresses are looked at.
const NETWORK_POLL: Duration = Duration::from_secs(2);
/// A terminal process gets SIGTERM (it restores the terminal), then SIGKILL after this.
#[cfg(target_os = "macos")]
const TERM_GRACE: Duration = Duration::from_secs(2);

/// What the guard says about an agent now.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// The check is off (or the agent is disabled): requests go freely.
    Off,
    /// No answer yet: Flux just started, the network changed, or the user asked again after a
    /// block. Nothing new starts meanwhile.
    Checking,
    /// The country isn't on this agent's blocked list.
    Allowed(Check),
    /// The country is on this agent's blocked list.
    Blocked(Check),
    /// The country couldn't be told: blocked as well (the author's rule).
    Unknown(Failure),
}

/// An answer of the check.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub location: Location,
    pub at: Instant,
}

/// A check that failed twice.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub error: String,
    pub at: Instant,
}

impl Verdict {
    /// The agent may go.
    pub fn allows(&self) -> bool {
        matches!(self, Verdict::Off | Verdict::Allowed(_))
    }

    /// The agent is blocked (the country is on its list or unknown).
    pub fn blocks(&self) -> bool {
        matches!(self, Verdict::Blocked(_) | Verdict::Unknown(_))
    }

    /// Where the network saw this route at the last answer.
    pub fn location(&self) -> Option<&Location> {
        match self {
            Verdict::Allowed(check) | Verdict::Blocked(check) => Some(&check.location),
            _ => None,
        }
    }

    /// When the last answer came.
    pub fn checked_at(&self) -> Option<Instant> {
        match self {
            Verdict::Allowed(check) | Verdict::Blocked(check) => Some(check.at),
            Verdict::Unknown(failure) => Some(failure.at),
            Verdict::Off | Verdict::Checking => None,
        }
    }

    /// Why the agent doesn't go, when it is blocked.
    pub fn refusal(&self) -> Option<Refusal> {
        match self {
            Verdict::Blocked(check) => Some(Refusal {
                country: Some(check.location.country.clone()),
            }),
            Verdict::Unknown(_) => Some(Refusal { country: None }),
            _ => None,
        }
    }

    /// What shows of the verdict: its kind and the country (an answer that only refreshes the time
    /// redraws nothing).
    fn sight(&self) -> (std::mem::Discriminant<Verdict>, Option<Location>) {
        (std::mem::discriminant(self), self.location().cloned())
    }
}

/// Why an agent doesn't go: the country on its list, or `None` — it couldn't be told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub country: Option<String>,
}

impl Refusal {
    /// Why, under a "blocked" title.
    pub fn reason(&self) -> String {
        match &self.country {
            Some(code) => trf("The IP address is in {0}.", &[&country_label(code)]),
            None => tr("Flux couldn't find out the country of the IP address.").to_string(),
        }
    }

    /// One sentence for a banner or a note in the chat.
    pub fn message(&self) -> String {
        match &self.country {
            Some(code) => trf(
                "Claude is blocked: the IP address is in {0}.",
                &[&country_label(code)],
            ),
            None => tr("Claude is blocked: Flux couldn't find out the country of the IP address.")
                .to_string(),
        }
    }
}

/// What the guard tells subscribers.
#[derive(Debug, Clone, PartialEq)]
pub enum RegionEvent {
    /// Some agent's verdict changed in a way that shows: the flag, the banners.
    Changed,
    /// `agent_id` became blocked: its sessions kill their processes.
    Blocked { agent_id: AgentId, refusal: Refusal },
    /// `agent_id` is allowed again after a block.
    Unblocked { agent_id: AgentId },
}

/// Whether an agent may go now ([`gate_for`]).
#[derive(Debug, Clone, PartialEq)]
pub enum Gate {
    Go,
    /// An answer is on its way: wait for it ([`wait_for`]).
    Wait,
    Refuse(Refusal),
}

type Waiter = Box<dyn FnOnce(Result<(), Refusal>, &mut App)>;

#[derive(Debug, Clone, PartialEq)]
struct AgentRules {
    active: bool,
    countries: Vec<String>,
    route: RouteKey,
    process_names: Vec<String>,
}

struct AgentGuardState {
    rules: AgentRules,
    verdict: Verdict,
    refusal: Option<Refusal>,
    working: HashSet<EntityId>,
    waiters: Vec<Waiter>,
    stops: Vec<Weak<AtomicBool>>,
}

#[derive(Debug, Clone)]
enum RouteOutcome {
    Checking,
    Answered(Result<Check, Failure>),
}

struct RouteState {
    outcome: RouteOutcome,
    check: Option<Task<()>>,
    generation: u64,
    timer: Option<Task<()>>,
}

impl Default for RouteState {
    fn default() -> Self {
        Self {
            outcome: RouteOutcome::Checking,
            check: None,
            generation: 0,
            timer: None,
        }
    }
}

pub struct RegionGuard {
    agents: HashMap<AgentId, AgentGuardState>,
    routes: HashMap<RouteKey, RouteState>,
    _network: Option<Task<()>>,
}

impl EventEmitter<RegionEvent> for RegionGuard {}

struct GlobalGuard(Entity<RegionGuard>);

impl Global for GlobalGuard {}

/// The guard of the app, once [`init`] has run.
pub fn global(cx: &App) -> Option<Entity<RegionGuard>> {
    cx.try_global::<GlobalGuard>()
        .map(|global| global.0.clone())
}

pub fn init(cx: &mut App) {
    let guard = cx.new(RegionGuard::new);
    cx.set_global(GlobalGuard(guard.clone()));
    cx.on_action(|_: &CheckCountry, cx| check_again(cx));
    cx.observe_new(move |_: &mut Workspace, _, cx: &mut Context<Workspace>| {
        cx.observe(&guard, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&guard, |workspace, _, event, cx| {
            crate::region_status::on_event(workspace, event, cx)
        })
        .detach();
    })
    .detach();
}

fn default_agent_id(cx: &App) -> AgentId {
    agent_registry::default_factory(cx).descriptor().id.clone()
}

/// The verdict for `agent_id` now (`Off` without the guard: tests).
pub fn verdict_for(agent_id: &str, cx: &App) -> Verdict {
    global(cx).map_or(Verdict::Off, |guard| guard.read(cx).verdict_of(agent_id))
}

/// The verdict for the default agent now (`Off` without the guard: tests).
pub fn verdict(cx: &App) -> Verdict {
    let id = default_agent_id(cx);
    verdict_for(id.as_str(), cx)
}

/// Snapshot of `(agent_id, effective_route, verdict)` for every registered agent (for the
/// multi-agent country popover and diagnostics).
#[allow(dead_code)]
pub fn agent_routes(cx: &App) -> Vec<(AgentId, RouteKey, Verdict)> {
    let Some(guard) = global(cx) else {
        return Vec::new();
    };
    let guard = guard.read(cx);
    agent_registry::all_factories(cx)
        .into_iter()
        .map(|factory| {
            let id = factory.descriptor().id.clone();
            let (route, verdict) = match guard.agents.get(&id) {
                Some(state) => (state.rules.route.clone(), state.verdict.clone()),
                None => (RouteKey::Direct, Verdict::Off),
            };
            (id, route, verdict)
        })
        .collect()
}

/// Whether `agent_id` may go now.
pub fn gate_for(agent_id: &str, fresh: bool, cx: &mut App) -> Gate {
    match global(cx) {
        Some(guard) => guard.update(cx, |guard, cx| guard.gate_for(agent_id, fresh, cx)),
        None => Gate::Go,
    }
}

/// Whether the default agent may go now.
pub fn gate(fresh: bool, cx: &mut App) -> Gate {
    let id = default_agent_id(cx);
    gate_for(id.as_str(), fresh, cx)
}

/// `then` runs on the next answer for `agent_id` (after [`Gate::Wait`]).
pub fn wait_for(
    agent_id: &str,
    cx: &mut App,
    then: impl FnOnce(Result<(), Refusal>, &mut App) + 'static,
) {
    match global(cx) {
        Some(guard) => guard.update(cx, |guard, cx| {
            if let Some(state) = guard.agents.get_mut(agent_id) {
                state.waiters.push(Box::new(then));
            } else {
                cx.defer(move |cx| then(Ok(()), cx));
            }
        }),
        None => then(Ok(()), cx),
    }
}

/// `then` runs on the next answer for the default agent (after [`Gate::Wait`]).
pub fn wait(cx: &mut App, then: impl FnOnce(Result<(), Refusal>, &mut App) + 'static) {
    let id = default_agent_id(cx);
    wait_for(id.as_str(), cx, then);
}

/// Runs `then` once `agent_id` may go — always deferred so `then` may update the caller's entity.
#[allow(dead_code)]
pub fn when_allowed_for(
    agent_id: &str,
    cx: &mut App,
    then: impl FnOnce(Result<(), Refusal>, &mut App) + 'static,
) {
    match gate_for(agent_id, true, cx) {
        Gate::Go => cx.defer(move |cx| then(Ok(()), cx)),
        Gate::Refuse(refusal) => cx.defer(move |cx| then(Err(refusal), cx)),
        Gate::Wait => wait_for(agent_id, cx, then),
    }
}

/// Runs `then` once the default agent may go.
pub fn when_allowed(cx: &mut App, then: impl FnOnce(Result<(), Refusal>, &mut App) + 'static) {
    let id = default_agent_id(cx);
    when_allowed_for(id.as_str(), cx, then);
}

/// "Claude is blocked" notification with the reason and "Check Again".
pub fn notification(refusal: &Refusal) -> Notification {
    Notification::error(tr("Claude is blocked"))
        .body(refusal.reason())
        .action(tr("Check Again"), CheckCountry)
        .group(NotificationGroup::Claude)
}

/// A stop flag for a one-shot `agent_id` run ([`flux_agent::AgentFactory::ask`]): set when
/// `agent_id` becomes blocked.
pub fn stop_flag_for(agent_id: &str, cx: &mut App) -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));
    if let Some(guard) = global(cx) {
        guard.update(cx, |guard, _| {
            if let Some(state) = guard.agents.get_mut(agent_id) {
                state.stops.retain(|stop| stop.strong_count() > 0);
                state.stops.push(Arc::downgrade(&flag));
            }
        });
    }
    flag
}

/// A stop flag for the default agent's one-shot run.
#[allow(dead_code)]
pub fn stop_flag(cx: &mut App) -> Arc<AtomicBool> {
    let id = default_agent_id(cx);
    stop_flag_for(id.as_str(), cx)
}

/// A session of `agent_id` started or stopped working: the check pace for its route follows.
pub fn note_working_for(agent_id: &str, id: EntityId, working: bool, cx: &mut App) {
    let Some(guard) = global(cx) else {
        return;
    };
    guard.update(cx, |guard, cx| {
        let Some(route) = guard.agents.get(agent_id).map(|s| s.rules.route.clone()) else {
            return;
        };
        let was_working = guard.route_is_working(&route);
        if let Some(state) = guard.agents.get_mut(agent_id) {
            if working {
                state.working.insert(id);
            } else {
                state.working.remove(&id);
            }
        }
        if was_working != guard.route_is_working(&route) {
            guard.schedule_route(&route, cx);
        }
    });
}

/// "Check Again": refreshes every active route (resetting any currently blocked route to Checking).
pub fn check_again(cx: &mut App) {
    if let Some(guard) = global(cx) {
        guard.update(cx, |guard, cx| guard.check_all(false, cx));
    }
}

/// The `region:<code>` step of a scenario: overrides all routes' detected country and checks now.
#[cfg(feature = "scenario")]
pub fn simulate(code: &str, cx: &mut App) {
    *OVERRIDE.lock().unwrap_or_else(|err| err.into_inner()) = Some(code.to_string());
    if let Some(guard) = global(cx) {
        guard.update(cx, |guard, cx| guard.check_all(true, cx));
    }
}

impl RegionGuard {
    fn new(cx: &mut Context<Self>) -> Self {
        cx.observe_global::<Settings>(|this, cx| this.rules_changed(cx))
            .detach();
        let mut guard = Self {
            agents: HashMap::new(),
            routes: HashMap::new(),
            _network: None,
        };
        guard.sync_agents(cx, true);
        if guard.any_active() {
            guard.watch_network(cx);
        }
        guard
    }

    pub fn verdict_of(&self, agent_id: &str) -> Verdict {
        self.agents
            .get(agent_id)
            .map_or(Verdict::Off, |state| state.verdict.clone())
    }

    /// Blocked countries list for `agent_id`.
    #[allow(dead_code)]
    pub fn countries_for(&self, agent_id: &str) -> &[String] {
        self.agents
            .get(agent_id)
            .map_or(&[], |state| state.rules.countries.as_slice())
    }

    /// Blocked countries list for the default agent (`"claude"` fallback).
    pub fn countries(&self) -> &[String] {
        self.agents
            .get("claude")
            .or_else(|| self.agents.values().next())
            .map_or(&[], |state| state.rules.countries.as_slice())
    }

    /// Whether any active route check is currently running.
    pub fn is_checking(&self) -> bool {
        self.routes.values().any(|route| route.check.is_some())
    }

    fn any_active(&self) -> bool {
        self.agents.values().any(|state| state.rules.active)
    }

    fn active_routes(&self) -> HashSet<RouteKey> {
        self.agents
            .values()
            .filter(|state| state.rules.active)
            .map(|state| state.rules.route.clone())
            .collect()
    }

    fn route_is_working(&self, route: &RouteKey) -> bool {
        self.agents.values().any(|state| {
            state.rules.active && &state.rules.route == route && !state.working.is_empty()
        })
    }

    fn rules_changed(&mut self, cx: &mut Context<Self>) {
        self.sync_agents(cx, false);
        if self.any_active() {
            if self._network.is_none() {
                self.watch_network(cx);
            }
        } else {
            self._network = None;
        }
    }

    fn sync_agents(&mut self, cx: &mut Context<Self>, initial: bool) {
        let factories = agent_registry::all_factories(cx);
        let mut routes_to_check: HashSet<RouteKey> = HashSet::new();

        for factory in factories {
            let id = factory.descriptor().id.clone();
            let settings = agent_registry::agent_settings(id.as_str(), cx);
            let route = factory.effective_route(&settings);
            let rules = AgentRules {
                active: settings.enabled && settings.country_check,
                countries: settings.blocked_countries,
                route: route.clone(),
                process_names: factory.descriptor().process_names.clone(),
            };

            let existing = self.agents.get(&id).map(|s| s.rules.clone());
            if existing.as_ref() == Some(&rules) && !initial {
                continue;
            }

            let entry = self
                .agents
                .entry(id.clone())
                .or_insert_with(|| AgentGuardState {
                    rules: rules.clone(),
                    verdict: Verdict::Off,
                    refusal: None,
                    working: HashSet::new(),
                    waiters: Vec::new(),
                    stops: Vec::new(),
                });
            entry.rules = rules.clone();

            if !rules.active {
                self.set_agent_verdict(&id, Verdict::Off, cx);
                self.answer_waiters(&id, cx);
            } else if let Some(route_state) = self.routes.get(&route) {
                let verdict = judge_outcome(&rules.countries, &route_state.outcome);
                self.set_agent_verdict(&id, verdict, cx);
                self.answer_waiters(&id, cx);
            } else {
                self.routes.insert(route.clone(), RouteState::default());
                self.set_agent_verdict(&id, Verdict::Checking, cx);
                routes_to_check.insert(route);
            }
        }

        // Prune routes no longer used by any active agent.
        let active = self.active_routes();
        self.routes.retain(|route, _| active.contains(route));

        for route in routes_to_check {
            self.check_route(route, true, cx);
        }
    }

    fn gate_for(&mut self, agent_id: &str, fresh: bool, cx: &mut Context<Self>) -> Gate {
        let Some((verdict, route)) = self
            .agents
            .get(agent_id)
            .map(|state| (state.verdict.clone(), state.rules.route.clone()))
        else {
            return Gate::Go;
        };
        match verdict {
            Verdict::Off => Gate::Go,
            Verdict::Allowed(check) if !fresh || check.at.elapsed() <= FRESH => Gate::Go,
            Verdict::Allowed(_) | Verdict::Checking => {
                self.check_route(route, false, cx);
                Gate::Wait
            }
            verdict => Gate::Refuse(verdict.refusal().expect("a blocking verdict")),
        }
    }

    fn check_all(&mut self, force_reset: bool, cx: &mut Context<Self>) {
        let routes: Vec<RouteKey> = self.active_routes().into_iter().collect();
        for route in routes {
            let blocked_on_route = self.agents.values().any(|state| {
                state.rules.active && state.rules.route == route && !state.verdict.allows()
            });
            self.check_route(route, force_reset || blocked_on_route, cx);
        }
    }

    /// Runs a single network check for `route` and updates all agents bound to that route.
    fn check_route(&mut self, route: RouteKey, reset: bool, cx: &mut Context<Self>) {
        if !self.active_routes().contains(&route) {
            return;
        }
        let state = self.routes.entry(route.clone()).or_default();
        if reset {
            state.outcome = RouteOutcome::Checking;
        }
        let already_running = state.check.is_some();
        if already_running && !reset {
            return;
        }
        state.generation += 1;
        let generation = state.generation;

        if reset {
            let affected: Vec<AgentId> = self
                .agents
                .iter()
                .filter(|(_, a)| a.rules.active && a.rules.route == route)
                .map(|(id, _)| id.clone())
                .collect();
            for id in affected {
                if self
                    .agents
                    .get(&id)
                    .is_some_and(|a| a.verdict != Verdict::Checking)
                {
                    self.set_agent_verdict(&id, Verdict::Checking, cx);
                }
            }
        }

        let route_for_task = route.clone();
        let task = cx.spawn(async move |this, cx| {
            let mut result = cx
                .background_spawn({
                    let route = route_for_task.clone();
                    async move { locate(&route) }
                })
                .await;
            if result.is_err() {
                cx.background_executor().timer(RETRY).await;
                result = cx
                    .background_spawn({
                        let route = route_for_task.clone();
                        async move { locate(&route) }
                    })
                    .await;
            }
            this.update(cx, |this, cx| {
                if let Some(state) = this.routes.get_mut(&route_for_task)
                    && state.generation == generation
                {
                    state.check = None;
                    this.route_answered(&route_for_task, result, cx);
                }
            })
            .ok();
        });
        if let Some(state) = self.routes.get_mut(&route) {
            state.check = Some(task);
        }
    }

    fn route_answered(
        &mut self,
        route: &RouteKey,
        result: Result<Location, String>,
        cx: &mut Context<Self>,
    ) {
        let at = Instant::now();
        let outcome = match result {
            Ok(location) => RouteOutcome::Answered(Ok(Check { location, at })),
            Err(error) => {
                log::warn!("country check ({route:?}): {error}");
                RouteOutcome::Answered(Err(Failure { error, at }))
            }
        };
        if let Some(state) = self.routes.get_mut(route) {
            state.outcome = outcome.clone();
        }

        let affected: Vec<(AgentId, Vec<String>)> = self
            .agents
            .iter()
            .filter(|(_, a)| a.rules.active && &a.rules.route == route)
            .map(|(id, a)| (id.clone(), a.rules.countries.clone()))
            .collect();
        for (id, countries) in affected {
            let verdict = judge_outcome(&countries, &outcome);
            self.set_agent_verdict(&id, verdict, cx);
            self.answer_waiters(&id, cx);
        }
        self.schedule_route(route, cx);
    }

    fn answer_waiters(&mut self, agent_id: &AgentId, cx: &mut Context<Self>) {
        let Some(state) = self.agents.get_mut(agent_id) else {
            return;
        };
        if state.waiters.is_empty() || matches!(state.verdict, Verdict::Checking) {
            return;
        }
        let outcome = match state.verdict.refusal() {
            Some(refusal) => Err(refusal),
            None => Ok(()),
        };
        let waiters = std::mem::take(&mut state.waiters);
        cx.defer(move |cx| {
            for waiter in waiters {
                waiter(outcome.clone(), cx);
            }
        });
    }

    fn set_agent_verdict(&mut self, agent_id: &AgentId, verdict: Verdict, cx: &mut Context<Self>) {
        let Some(state) = self.agents.get_mut(agent_id) else {
            return;
        };
        let before = std::mem::replace(&mut state.verdict, verdict);
        let sight_changed = before.sight() != state.verdict.sight();
        let newly_blocked = state.verdict.blocks() && !before.blocks();
        let is_checking = state.verdict == Verdict::Checking;
        let new_refusal = state.verdict.refusal();
        let refusal_changed = !is_checking && new_refusal != state.refusal;
        if refusal_changed {
            state.refusal = new_refusal.clone();
        }

        if newly_blocked {
            let stops: Vec<Arc<AtomicBool>> = state
                .stops
                .drain(..)
                .filter_map(|stop| stop.upgrade())
                .collect();
            let process_names = state.rules.process_names.clone();
            for stop in stops {
                stop.store(true, Ordering::Relaxed);
            }
            if !process_names.is_empty() {
                #[cfg(any(target_os = "macos", windows))]
                std::thread::Builder::new()
                    .name(format!("region-stop-{agent_id}"))
                    .spawn(move || stop_agent_processes(&process_names))
                    .ok();
            }
        }

        if sight_changed {
            cx.emit(RegionEvent::Changed);
            cx.notify();
        }
        if refusal_changed {
            cx.emit(match new_refusal {
                Some(refusal) => {
                    log::warn!(
                        "country check: agent {} is blocked ({:?})",
                        agent_id,
                        refusal.country
                    );
                    RegionEvent::Blocked {
                        agent_id: agent_id.clone(),
                        refusal,
                    }
                }
                None => RegionEvent::Unblocked {
                    agent_id: agent_id.clone(),
                },
            });
        }
    }

    fn schedule_route(&mut self, route: &RouteKey, cx: &mut Context<Self>) {
        if !self.active_routes().contains(route) {
            if let Some(state) = self.routes.get_mut(route) {
                state.timer = None;
            }
            return;
        }
        let pace = if self.route_is_working(route) {
            WORKING_PACE
        } else {
            IDLE_PACE
        };
        let since = self
            .routes
            .get(route)
            .map_or(Duration::ZERO, |state| match &state.outcome {
                RouteOutcome::Answered(Ok(check)) => check.at.elapsed(),
                RouteOutcome::Answered(Err(failure)) => failure.at.elapsed(),
                RouteOutcome::Checking => Duration::ZERO,
            });
        let wait = pace.saturating_sub(since);
        let route_for_task = route.clone();
        let timer = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            this.update(cx, |this, cx| this.check_route(route_for_task, false, cx))
                .ok();
        });
        if let Some(state) = self.routes.get_mut(route) {
            state.timer = Some(timer);
        }
    }

    fn watch_network(&mut self, cx: &mut Context<Self>) {
        self._network = Some(cx.spawn(async move |this, cx| {
            let mut last = cx.background_spawn(async { network_fingerprint() }).await;
            loop {
                cx.background_executor().timer(NETWORK_POLL).await;
                let now = cx.background_spawn(async { network_fingerprint() }).await;
                if now == last {
                    continue;
                }
                last = now;
                if this
                    .update(cx, |this, cx| this.check_all(true, cx))
                    .is_err()
                {
                    break;
                }
            }
        }));
    }
}

fn judge_outcome(blocked_countries: &[String], outcome: &RouteOutcome) -> Verdict {
    match outcome {
        RouteOutcome::Checking => Verdict::Checking,
        RouteOutcome::Answered(Ok(check)) => {
            if blocked_countries.contains(&check.location.country) {
                Verdict::Blocked(check.clone())
            } else {
                Verdict::Allowed(check.clone())
            }
        }
        RouteOutcome::Answered(Err(failure)) => Verdict::Unknown(failure.clone()),
    }
}

/// The country set by a scenario's `region:` step.
static OVERRIDE: Mutex<Option<String>> = Mutex::new(None);

fn locate(route: &RouteKey) -> Result<Location, String> {
    let set = OVERRIDE
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .clone();
    if let Some(code) = set {
        return pretend(&code);
    }
    if let Some(path) = std::env::var_os("FLUX_REGION_FILE").filter(|path| !path.is_empty()) {
        return pretend(&std::fs::read_to_string(&path).unwrap_or_default());
    }
    #[cfg(feature = "scenario")]
    if std::env::var_os("FLUX_SCENARIO").is_some() {
        return pretend("FI 203.0.113.7");
    }
    region::detect(route)
}

fn pretend(text: &str) -> Result<Location, String> {
    let mut words = text.split_whitespace();
    let country = words
        .next()
        .and_then(region::normalize)
        .ok_or_else(|| format!("no country in {text:?}"))?;
    Ok(Location {
        country,
        ip: words.next().map(str::to_string),
    })
}

/// "Finland (FI)" in the language of the interface; the code alone when the system has no name.
pub fn country_label(code: &str) -> String {
    match country_name(code) {
        Some(name) => format!("{name} ({code})"),
        None => code.to_string(),
    }
}

/// The flag of a country: 🇫🇮.
pub fn flag(code: &str) -> String {
    region::flag(code)
}

#[cfg(target_os = "macos")]
pub fn country_name(code: &str) -> Option<String> {
    use core_foundation::base::TCFType;
    use core_foundation::string::{CFString, CFStringRef};
    use core_foundation_sys::base::{CFRelease, kCFAllocatorDefault};
    use core_foundation_sys::locale::{
        CFLocaleCopyDisplayNameForPropertyValue, CFLocaleCreate, kCFLocaleCountryCode,
    };

    let code = region::normalize(code)?;
    let language = CFString::new(crate::i18n::lang_code());
    let value = CFString::new(&code);
    // SAFETY: the locale is created and released here; the name comes with the create rule.
    unsafe {
        let locale = CFLocaleCreate(kCFAllocatorDefault, language.as_concrete_TypeRef());
        if locale.is_null() {
            return None;
        }
        let name: CFStringRef = CFLocaleCopyDisplayNameForPropertyValue(
            locale,
            kCFLocaleCountryCode,
            value.as_concrete_TypeRef(),
        );
        CFRelease(locale.cast());
        if name.is_null() {
            return None;
        }
        Some(CFString::wrap_under_create_rule(name).to_string())
    }
}

#[cfg(windows)]
pub fn country_name(code: &str) -> Option<String> {
    use windows_sys::Win32::Globalization::{GEO_FRIENDLYNAME, GetGeoInfoEx};

    let code = region::normalize(code)?;
    let interface = crate::i18n::lang_code();
    let same_language = crate::i18n::system_languages()
        .first()
        .and_then(|tag| tag.split(['-', '_']).next())
        .is_some_and(|primary| primary.eq_ignore_ascii_case(interface));
    if !same_language {
        return None;
    }
    let location: Vec<u16> = code.encode_utf16().chain(Some(0)).collect();
    let mut name = [0u16; 128];
    // SAFETY: a NUL-terminated code; the call writes at most the buffer's length.
    let len = unsafe {
        GetGeoInfoEx(
            location.as_ptr(),
            GEO_FRIENDLYNAME,
            name.as_mut_ptr(),
            name.len() as i32,
        )
    };
    let len = usize::try_from(len).ok().filter(|&len| len > 0)?;
    let name = String::from_utf16_lossy(&name[..len.min(name.len())]);
    let name = name.trim_end_matches('\0').trim();
    (!name.is_empty()).then(|| name.to_string())
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn country_name(_code: &str) -> Option<String> {
    None
}

#[cfg(target_os = "macos")]
fn network_fingerprint() -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::ffi::CStr;
    use std::hash::{Hash, Hasher};

    let mut found: Vec<(String, Vec<u8>)> = Vec::new();
    let mut addresses: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: `getifaddrs` fills a list freed below; each entry is read while the list lives.
    unsafe {
        if libc::getifaddrs(&mut addresses) != 0 {
            return 0;
        }
        let mut entry = addresses;
        while let Some(interface) = entry.as_ref() {
            entry = interface.ifa_next;
            let flags = interface.ifa_flags;
            let up = flags & libc::IFF_UP as u32 != 0 && flags & libc::IFF_LOOPBACK as u32 == 0;
            let Some(address) = interface.ifa_addr.as_ref().filter(|_| up) else {
                continue;
            };
            let size = match i32::from(address.sa_family) {
                libc::AF_INET => std::mem::size_of::<libc::sockaddr_in>(),
                libc::AF_INET6 => std::mem::size_of::<libc::sockaddr_in6>(),
                _ => continue,
            };
            let bytes = std::slice::from_raw_parts(interface.ifa_addr.cast::<u8>(), size);
            let name = CStr::from_ptr(interface.ifa_name)
                .to_string_lossy()
                .into_owned();
            found.push((name, bytes.to_vec()));
        }
        libc::freeifaddrs(addresses);
    }
    found.sort();
    let mut hasher = DefaultHasher::new();
    found.hash(&mut hasher);
    hasher.finish()
}

#[cfg(windows)]
fn network_fingerprint() -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::ffi::CStr;
    use std::hash::{Hash, Hasher};

    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
        GetAdaptersAddresses, IF_TYPE_SOFTWARE_LOOPBACK, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows_sys::Win32::Networking::WinSock::AF_UNSPEC;
    const ERROR_BUFFER_OVERFLOW: u32 = 111;

    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size: u32 = 16 * 1024;
    let mut buffer: Vec<u64> = Vec::new();
    for _ in 0..3 {
        buffer = vec![0; (size as usize).div_ceil(8)];
        // SAFETY: the buffer holds `size` bytes, as `size` says; the call writes the list into it.
        let result = unsafe {
            GetAdaptersAddresses(
                u32::from(AF_UNSPEC),
                flags,
                std::ptr::null(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        match result {
            0 => break,
            ERROR_BUFFER_OVERFLOW => buffer.clear(),
            _ => return 0,
        }
    }
    if buffer.is_empty() {
        return 0;
    }
    let mut found: Vec<(String, Vec<u8>)> = Vec::new();
    let mut adapter = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
    // SAFETY: the list and its addresses live in the buffer, which outlives the walk.
    unsafe {
        while let Some(current) = adapter.as_ref() {
            adapter = current.Next;
            if current.OperStatus != IfOperStatusUp || current.IfType == IF_TYPE_SOFTWARE_LOOPBACK {
                continue;
            }
            let name = if current.AdapterName.is_null() {
                String::new()
            } else {
                CStr::from_ptr(current.AdapterName.cast())
                    .to_string_lossy()
                    .into_owned()
            };
            let mut address = current.FirstUnicastAddress;
            while let Some(unicast) = address.as_ref() {
                address = unicast.Next;
                let socket = unicast.Address;
                let Ok(len) = usize::try_from(socket.iSockaddrLength) else {
                    continue;
                };
                if socket.lpSockaddr.is_null() || len == 0 {
                    continue;
                }
                let bytes = std::slice::from_raw_parts(socket.lpSockaddr.cast::<u8>(), len);
                found.push((name.clone(), bytes.to_vec()));
            }
        }
    }
    found.sort();
    let mut hasher = DefaultHasher::new();
    found.hash(&mut hasher);
    hasher.finish()
}

#[cfg(not(any(target_os = "macos", windows)))]
fn network_fingerprint() -> u64 {
    0
}

/// Ends every descendant process matching `names` (e.g. `["claude"]` or `["agy"]`) started by this
/// Flux directly or through its terminals: SIGTERM, then SIGKILL after [`TERM_GRACE`].
#[cfg(target_os = "macos")]
fn stop_agent_processes(names: &[String]) {
    let me = std::process::id() as libc::pid_t;
    let found: Vec<libc::pid_t> = processes::all()
        .into_iter()
        .filter(|&pid| {
            pid != me && processes::matches_agent(pid, names) && processes::descends(pid, me)
        })
        .collect();
    if found.is_empty() {
        return;
    }
    log::warn!(
        "country check: stopping {} processes matching {:?}",
        found.len(),
        names
    );
    for &pid in &found {
        // SAFETY: a signal to a descendant process found above.
        unsafe { libc::kill(pid, libc::SIGTERM) };
    }
    std::thread::sleep(TERM_GRACE);
    for &pid in &found {
        if processes::matches_agent(pid, names) && processes::descends(pid, me) {
            // SAFETY: as above; it is still that process.
            unsafe { libc::kill(pid, libc::SIGKILL) };
        }
    }
}

#[cfg(windows)]
fn stop_agent_processes(names: &[String]) {
    use flux_platform::process;

    let me = std::process::id();
    let list = process::list();
    let found: Vec<u32> = process::descendants(&list, me, process::started)
        .into_iter()
        .filter(|&pid| processes::matches_agent(pid, names))
        .collect();
    if found.is_empty() {
        return;
    }
    log::warn!(
        "country check: stopping {} processes matching {:?}",
        found.len(),
        names
    );
    for pid in found {
        process::terminate(pid);
    }
}

/// Returns true when `executable` (and lazily `arguments` for Node) matches any of `names`.
pub(crate) fn matches_agent_program(
    executable: &str,
    names: &[String],
    arguments: impl FnOnce() -> String,
) -> bool {
    let file = executable.rsplit(['/', '\\']).next().unwrap_or_default();
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    if names.iter().any(|name| {
        let want = name.rsplit_once('.').map_or(name.as_str(), |(s, _)| s);
        stem.eq_ignore_ascii_case(want)
    }) {
        return true;
    }
    let wants_claude = names.iter().any(|n| n.eq_ignore_ascii_case("claude"));
    wants_claude
        && stem.eq_ignore_ascii_case("node")
        && arguments()
            .replace('\\', "/")
            .contains("@anthropic-ai/claude-code")
}

#[cfg(windows)]
mod processes {
    pub fn matches_agent(pid: u32, names: &[String]) -> bool {
        let Some(path) = flux_platform::process::executable(pid) else {
            return false;
        };
        super::matches_agent_program(&path.to_string_lossy(), names, || {
            command_line(pid).unwrap_or_default()
        })
    }

    fn command_line(pid: u32) -> Option<String> {
        use windows_sys::Wdk::System::Threading::{
            NtQueryInformationProcess, ProcessCommandLineInformation,
        };
        use windows_sys::Win32::Foundation::{CloseHandle, UNICODE_STRING};
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        // SAFETY: the handle is checked before use and closed after.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return None;
            }
            let mut size = 0u32;
            NtQueryInformationProcess(
                process,
                ProcessCommandLineInformation,
                std::ptr::null_mut(),
                0,
                &mut size,
            );
            let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
            let status = if size == 0 {
                -1
            } else {
                NtQueryInformationProcess(
                    process,
                    ProcessCommandLineInformation,
                    buffer.as_mut_ptr().cast(),
                    size,
                    &mut size,
                )
            };
            CloseHandle(process);
            if status != 0 {
                return None;
            }
            let text = &*buffer.as_ptr().cast::<UNICODE_STRING>();
            if text.Buffer.is_null() {
                return None;
            }
            let chars = std::slice::from_raw_parts(text.Buffer, usize::from(text.Length) / 2);
            Some(String::from_utf16_lossy(chars))
        }
    }
}

#[cfg(target_os = "macos")]
mod processes {
    use std::mem::{MaybeUninit, size_of};

    use libc::{c_int, pid_t};

    pub fn all() -> Vec<pid_t> {
        // SAFETY: a null buffer asks for the count; the second call fills at most the buffer.
        unsafe {
            let count = libc::proc_listallpids(std::ptr::null_mut(), 0);
            if count <= 0 {
                return Vec::new();
            }
            let mut pids: Vec<pid_t> = vec![0; count as usize + 64];
            let bytes = (pids.len() * size_of::<pid_t>()) as c_int;
            let filled = libc::proc_listallpids(pids.as_mut_ptr().cast(), bytes);
            pids.truncate(filled.max(0) as usize);
            pids
        }
    }

    fn parent(pid: pid_t) -> Option<pid_t> {
        let mut info = MaybeUninit::<libc::proc_bsdinfo>::zeroed();
        let size = size_of::<libc::proc_bsdinfo>() as c_int;
        // SAFETY: the kernel writes at most `size` bytes into `info`.
        let written = unsafe {
            libc::proc_pidinfo(
                pid,
                libc::PROC_PIDTBSDINFO,
                0,
                info.as_mut_ptr().cast(),
                size,
            )
        };
        if written != size {
            return None;
        }
        // SAFETY: the whole struct was written.
        Some(unsafe { info.assume_init() }.pbi_ppid as pid_t)
    }

    pub fn descends(pid: pid_t, ancestor: pid_t) -> bool {
        let mut current = pid;
        for _ in 0..64 {
            match parent(current) {
                Some(parent) if parent == ancestor => return true,
                Some(parent) if parent > 1 => current = parent,
                _ => return false,
            }
        }
        false
    }

    pub fn matches_agent(pid: pid_t, names: &[String]) -> bool {
        let Some(path) = executable(pid) else {
            return false;
        };
        super::matches_agent_program(&path, names, || arguments(pid))
    }

    fn executable(pid: pid_t) -> Option<String> {
        let mut path = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        // SAFETY: the buffer outlives the call and its size is passed along.
        let len = unsafe { libc::proc_pidpath(pid, path.as_mut_ptr().cast(), path.len() as u32) };
        if len <= 0 {
            return None;
        }
        path.truncate(len as usize);
        String::from_utf8(path).ok()
    }

    fn arguments(pid: pid_t) -> String {
        let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
        let mut size: libc::size_t = 0;
        // SAFETY: first call asks for size, second fills at most `size` bytes.
        unsafe {
            if libc::sysctl(
                mib.as_mut_ptr(),
                3,
                std::ptr::null_mut(),
                &mut size,
                std::ptr::null_mut(),
                0,
            ) != 0
            {
                return String::new();
            }
            let mut buffer = vec![0u8; size];
            if libc::sysctl(
                mib.as_mut_ptr(),
                3,
                buffer.as_mut_ptr().cast(),
                &mut size,
                std::ptr::null_mut(),
                0,
            ) != 0
            {
                return String::new();
            }
            buffer.truncate(size);
            String::from_utf8_lossy(&buffer).replace('\0', " ")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenarios_pretend_a_country() {
        assert_eq!(
            pretend("ru 203.0.113.7\n"),
            Ok(Location {
                country: "RU".into(),
                ip: Some("203.0.113.7".into()),
            })
        );
        assert_eq!(
            pretend("FI"),
            Ok(Location {
                country: "FI".into(),
                ip: None,
            })
        );
        assert!(pretend("fail").is_err());
        assert!(pretend("").is_err());
    }

    #[test]
    fn verdicts_block_and_allow() {
        let check = Check {
            location: Location {
                country: "RU".into(),
                ip: None,
            },
            at: Instant::now(),
        };
        assert!(Verdict::Off.allows());
        assert!(!Verdict::Checking.allows() && !Verdict::Checking.blocks());
        assert!(Verdict::Allowed(check.clone()).allows());
        assert_eq!(
            Verdict::Blocked(check).refusal(),
            Some(Refusal {
                country: Some("RU".into())
            })
        );
        let failure = Verdict::Unknown(Failure {
            error: "offline".into(),
            at: Instant::now(),
        });
        assert!(failure.blocks());
        assert_eq!(failure.refusal(), Some(Refusal { country: None }));
    }

    #[test]
    fn the_network_has_a_fingerprint() {
        assert_eq!(network_fingerprint(), network_fingerprint());
    }

    #[test]
    fn matches_claude_and_agy_processes_independently() {
        let claude = vec!["claude".to_string()];
        let agy = vec!["agy".to_string()];
        let no_arguments = || -> String { panic!("asked for arguments of non-Node program") };

        assert!(matches_agent_program(
            r"C:\Users\me\.local\bin\claude.exe",
            &claude,
            no_arguments
        ));
        assert!(!matches_agent_program(
            r"C:\Users\me\.local\bin\claude.exe",
            &agy,
            no_arguments
        ));
        assert!(matches_agent_program(
            "/Users/me/.local/bin/agy",
            &agy,
            no_arguments
        ));
        assert!(!matches_agent_program(
            "/Users/me/.local/bin/agy",
            &claude,
            no_arguments
        ));
        assert!(!matches_agent_program(
            r"C:\Tools\claude-helper.exe",
            &claude,
            no_arguments
        ));
        let npm = || {
            r#""C:\Program Files\nodejs\node.exe" C:\Users\me\AppData\Roaming\npm\node_modules\@anthropic-ai\claude-code\cli.js"#.to_string()
        };
        assert!(matches_agent_program(
            r"C:\Program Files\nodejs\node.exe",
            &claude,
            npm
        ));
        assert!(!matches_agent_program(
            r"C:\Program Files\nodejs\node.exe",
            &agy,
            || panic!("agy should not inspect node arguments")
        ));
    }

    #[test]
    fn judge_outcome_evaluates_per_agent_country_lists() {
        let check_ru = RouteOutcome::Answered(Ok(Check {
            location: Location {
                country: "RU".into(),
                ip: Some("1.2.3.4".into()),
            },
            at: Instant::now(),
        }));
        assert!(judge_outcome(&["RU".into()], &check_ru).blocks());
        assert!(judge_outcome(&["CN".into()], &check_ru).allows());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn countries_have_names() {
        assert_eq!(country_name("FI").as_deref(), Some("Finland"));
        assert_eq!(country_name("XX"), None);
        assert_eq!(country_label("FI"), "Finland (FI)");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn this_process_descends_from_its_parent() {
        let me = std::process::id() as libc::pid_t;
        // SAFETY: reads this process's parent id.
        let parent = unsafe { libc::getppid() };
        assert!(processes::descends(me, parent));
        assert!(!processes::descends(parent, me));
        assert!(!processes::matches_agent(me, &["claude".into()]));
    }
}
