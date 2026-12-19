use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use flux_agent::AgentId;
use flux_agent::region::{self, Location, RouteKey};
use gpui::{AppContext as _, Context, EventEmitter};

use crate::base::agent_registry;
use crate::base::api::{Gate, RegionEvent};
use crate::base::model::region_guard::{
    AgentGuardState, AgentRules, Check, Failure, OVERRIDE, RegionGuard, RouteOutcome, RouteState,
    Verdict, judge_outcome, network_fingerprint, pretend, stop_agent_processes,
};
use crate::base::settings::Settings;

/// An allowing answer older than this is asked again before something new goes out.
pub const FRESH: Duration = Duration::from_secs(10);

/// The periodic checks: while a session works on a route, and otherwise.
const WORKING_PACE: Duration = Duration::from_secs(10);

const IDLE_PACE: Duration = Duration::from_secs(60);

/// A failed check is tried once more after this.
const RETRY: Duration = Duration::from_secs(2);

/// How often the network's interfaces and addresses are looked at.
const NETWORK_POLL: Duration = Duration::from_secs(2);

impl EventEmitter<RegionEvent> for RegionGuard {}

impl RegionGuard {
    pub(in crate::base::model::region_guard) fn new(cx: &mut Context<Self>) -> Self {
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

    pub(in crate::base::model::region_guard) fn route_is_working(&self, route: &RouteKey) -> bool {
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

    pub(in crate::base::model::region_guard) fn gate_for(
        &mut self,
        agent_id: &str,
        fresh: bool,
        cx: &mut Context<Self>,
    ) -> Gate {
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

    pub(in crate::base::model::region_guard) fn check_all(
        &mut self,
        force_reset: bool,
        cx: &mut Context<Self>,
    ) {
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

    pub(in crate::base::model::region_guard) fn schedule_route(
        &mut self,
        route: &RouteKey,
        cx: &mut Context<Self>,
    ) {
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
