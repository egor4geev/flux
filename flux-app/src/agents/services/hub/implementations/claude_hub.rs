use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use flux_agent::{AgentId, RateLimits, Status, UserInput};
use flux_plugin::claude_remote::{
    self as remote, AgentRegion, Limits, NewSession, RemoteAnswer, RemoteCall, RemoteEvent,
    RemoteMode, RemoteReply, RemoteRequest, RemoteSession, RemoteSteps, RollbackCheck,
    SessionState,
};
use gpui::{App, AppContext, Context, Entity, EntityId, Task};

use crate::agents::console::SessionRef;
use crate::agents::services::hub::{
    ClaudeHub, FollowedStore, Found, PostedText, Watched, agent_display_name,
    agents_list_from_stores, collect_generated_images, completed_generations, exit_error,
    flux_answer, global, group_steps, last_message_at, last_text, mode_role, no_session, post,
    projects, read_image, region_state, region_state_for, relative, remote_context, remote_limits,
    remote_mode, remote_request, seconds, session_model_name, start_new, steps_event,
    tell_default_agent, text_event, text_of, transcript_items, turn_end, turn_summary,
    unloaded_session,
};
use crate::agents::session::{ClaudeSession, SessionEvent};
use crate::agents::{self, ClaudeStore, ClaudeStoreEvent, ConsoleItem, LatestLimits};
use crate::base::{agent_registry, region_guard};
use crate::workspace::Workspace;

/// Claude's text and steps go out at most this often per session while they grow: about four a
/// second.
pub(in crate::agents::services::hub) const TEXT_PACE: Duration = Duration::from_millis(250);

/// The newest limits answer a plugin as they are this long; older ones — the CLI is asked again:
/// they change with no session of Flux running (Claude elsewhere, a window that reset), and a
/// session reports them only when a share moves.
const LIMITS_FRESH: Duration = Duration::from_secs(60);

/// An agent's limits probe that hasn't answered by then fails: its waiters get an answer and the
/// next call probes anew (`agy -p /usage` hangs while signed out).
const LIMITS_PROBE_TIMEOUT: Duration = Duration::from_secs(30);

/// A plugin waits for limits at most this long, the country check before the probe included.
const LIMITS_WAIT: Duration = Duration::from_secs(45);

impl ClaudeHub {
    pub(in crate::agents::services::hub) fn new(cx: &mut Context<Self>) -> Self {
        let region = region_guard::global(cx).map(|guard| {
            cx.subscribe(&guard, |hub, _, _: &region_guard::RegionEvent, cx| {
                hub.post_region(cx)
            })
        });
        tell_default_agent(cx);
        Self {
            stores: Vec::new(),
            sessions: HashMap::new(),
            posted: HashMap::new(),
            limits: HashMap::new(),
            probes: HashMap::new(),
            pending_new: Vec::new(),
            regions: HashMap::new(),
            // What plugins see before any window: only a change from it is news.
            agents_snapshot: agents_list_from_stores(&[], cx),
            _region: region,
            _limits: cx.observe_global::<LatestLimits>(|hub, cx| hub.post_limits(cx)),
            _settings: cx.observe_global::<crate::base::settings::Settings>(|hub, cx| {
                hub.check_agents_changed(cx);
            }),
        }
    }

    fn check_agents_changed(&mut self, cx: &mut Context<Self>) {
        let stores = self.live_stores();
        let now = agents_list_from_stores(&stores, cx);
        if now == self.agents_snapshot {
            return;
        }
        tell_default_agent(cx);
        self.agents_snapshot = now;
        cx.defer(|cx| {
            crate::plugins::plugin_services::broadcast_agents_changed(cx);
            for window in cx.windows() {
                if let Some(window) = window.downcast::<Workspace>()
                    && let Ok(workspace) = window.read(cx)
                {
                    workspace.plugins.read(cx).broadcast_agents_changed();
                }
            }
        });
    }

    // --- Following the windows ---

    /// A window's store, made just now (nothing in it yet).
    pub(in crate::agents::services::hub) fn follow(
        &mut self,
        store: Entity<ClaudeStore>,
        cx: &mut Context<Self>,
    ) {
        let id = store.entity_id();
        let subscriptions = [
            cx.subscribe(&store, Self::on_store_event),
            // The window closed: its sessions end with it and leave the plugins' list.
            cx.observe_release(&store, move |hub, _, cx| hub.store_gone(id, cx)),
        ];
        self.stores.push(FollowedStore {
            store: store.downgrade(),
            _subscriptions: subscriptions,
        });
    }

    fn store_gone(&mut self, id: EntityId, cx: &mut Context<Self>) {
        self.stores
            .retain(|followed| followed.store.entity_id() != id);
        self.sessions.retain(|_, watched| watched.store != id);
        let gone: Vec<String> = self
            .posted
            .iter()
            .filter(|(_, (store, _))| *store == id)
            .map(|(session, _)| session.clone())
            .collect();
        for session in gone {
            self.posted.remove(&session);
            post(RemoteEvent::SessionGone(session));
        }
        for (store, _, _, reply) in self.pending_new.extract_if(.., |(store, ..)| *store == id) {
            let _ = store;
            let _ = reply.send(RemoteReply::Failed("The window closed".into()));
        }
        cx.notify();
    }

    pub(in crate::agents::services::hub) fn live_stores(&self) -> Vec<Entity<ClaudeStore>> {
        self.stores
            .iter()
            .filter_map(|followed| followed.store.upgrade())
            .collect()
    }

    fn on_store_event(
        &mut self,
        store: Entity<ClaudeStore>,
        event: &ClaudeStoreEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            ClaudeStoreEvent::SessionAdded(session)
            | ClaudeStoreEvent::SessionRestored { session, .. } => {
                self.watch(session, store.entity_id(), cx)
            }
            ClaudeStoreEvent::SessionRemoved(session) => {
                self.sessions.remove(&session.entity_id());
            }
            ClaudeStoreEvent::Changed => {
                self.start_waiting(&store, cx);
                self.check_agents_changed(cx);
            }
            _ => {}
        }
        self.sync_store(&store, cx);
    }

    /// Follows a session of a window: what it had so far isn't news.
    /// Automated flow sessions are excluded so remote bots never see or mutate them.
    fn watch(&mut self, session: &Entity<ClaudeSession>, store: EntityId, cx: &mut Context<Self>) {
        if session.read(cx).is_flow() || self.sessions.contains_key(&session.entity_id()) {
            return;
        }
        let subscription = cx.subscribe(session, Self::on_session_event);
        self.sessions.insert(
            session.entity_id(),
            Watched {
                session: session.downgrade(),
                store,
                _subscription: subscription,
                text: None,
                steps: None,
                baseline: true,
                loads: 0,
                pace: None,
                streamed: None,
                request: None,
                numbers: HashMap::new(),
                posted_images: HashSet::new(),
            },
        );
        self.flush(session.entity_id(), cx);
    }

    fn on_session_event(
        &mut self,
        session: Entity<ClaudeSession>,
        event: &SessionEvent,
        cx: &mut Context<Self>,
    ) {
        let key = session.entity_id();
        let Some(id) = session.read(cx).cli_id().map(str::to_string) else {
            return;
        };
        match event {
            // Streamed text, a step's progress: paced. The permission mode has no event of its own
            // (Flux's menu, an approved plan, the CLI's word after a plugin's `set-mode` all come as a
            // redraw): a new one goes at once.
            SessionEvent::Changed => {
                self.stream(key, cx);
                let model = session.read(cx).model();
                let mode = remote_mode(model.info.current_mode_role());
                let context = model.context.map(remote_context);
                let title = model.info.title.as_deref().unwrap_or("");
                let model_name = session_model_name(model);
                let unchanged = self.posted.get(&id).is_none_or(|(_, posted)| {
                    posted.mode == mode
                        && posted.context == context
                        && posted.title == title
                        && posted.model == model_name
                });
                if unchanged {
                    return;
                }
            }
            SessionEvent::PendingAdded(request) => {
                // What Claude wrote before it asks goes first.
                self.flush(key, cx);
                if let Some(remote) = self.request_of(&session, request, cx) {
                    post(RemoteEvent::Request {
                        session: id,
                        request: remote,
                    });
                }
            }
            SessionEvent::PendingRemoved(request) => post(RemoteEvent::Resolved {
                session: id,
                request: request.clone(),
            }),
            SessionEvent::TurnFinished { is_error } => {
                self.flush(key, cx);
                let model = session.read(cx).model();
                if let Some(summary) = turn_summary(model, *is_error) {
                    post(RemoteEvent::TurnEnded {
                        session: id,
                        summary,
                    });
                }
            }
            SessionEvent::Exited => {
                self.flush(key, cx);
                let model = session.read(cx).model();
                let agent_name = agent_display_name(model.info.agent_id.as_str(), cx);
                if let Some(error) = exit_error(model, &agent_name) {
                    post(RemoteEvent::Failed { session: id, error });
                }
            }
            _ => {}
        }
        if let Some(store) = self.store_of(key) {
            self.sync_store(&store, cx);
        }
    }

    fn store_of(&self, session: EntityId) -> Option<Entity<ClaudeStore>> {
        let store = self.sessions.get(&session)?.store;
        self.live_stores()
            .into_iter()
            .find(|known| known.entity_id() == store)
    }

    // --- Sessions ---

    /// Posts what changed of the store's sessions; those it no longer lists are gone.
    fn sync_store(&mut self, store: &Entity<ClaudeStore>, cx: &mut Context<Self>) {
        let store_id = store.entity_id();
        let list = self.store_sessions(store, cx);
        let listed: HashSet<String> = list.iter().map(|session| session.id.clone()).collect();
        for session in list {
            match self.posted.get_mut(&session.id) {
                Some((owner, known)) if *known == session => *owner = store_id,
                _ => {
                    self.posted
                        .insert(session.id.clone(), (store_id, session.clone()));
                    post(RemoteEvent::Session(Box::new(session)));
                }
            }
        }
        let gone: Vec<String> = self
            .posted
            .iter()
            .filter(|(id, (owner, _))| *owner == store_id && !listed.contains(*id))
            .map(|(id, _)| id.clone())
            .collect();
        for id in gone {
            self.posted.remove(&id);
            post(RemoteEvent::SessionGone(id));
        }
    }

    /// The sessions of a window's pult: the live ones and the unloaded ones of «Сейчас».
    fn store_sessions(
        &mut self,
        store: &Entity<ClaudeStore>,
        cx: &mut Context<Self>,
    ) -> Vec<RemoteSession> {
        let items = store.read(cx).console(cx);
        let window = store
            .read(cx)
            .plugins()
            .and_then(|plugins| plugins.upgrade())
            .map(|plugins| plugins.read(cx).window_id());
        let root = store.read(cx).root().map(Path::to_path_buf);
        let mut list: Vec<RemoteSession> = Vec::new();
        for item in items {
            let session = match item {
                ConsoleItem::Live(session) => self.live_session(&session, store, window, cx),
                ConsoleItem::Unloaded(saved) => Some(unloaded_session(&saved, root.as_deref(), cx)),
            };
            if let Some(session) = session
                && !list.iter().any(|known| known.id == session.id)
            {
                list.push(session);
            }
        }
        list
    }

    fn live_session(
        &mut self,
        session: &Entity<ClaudeSession>,
        store: &Entity<ClaudeStore>,
        window: Option<u64>,
        cx: &mut Context<Self>,
    ) -> Option<RemoteSession> {
        if session.read(cx).is_flow() {
            return None;
        }
        let request = {
            let model = session.read(cx).model();
            model.pending.first().map(|pending| pending.id.clone())
        };
        let request = request.and_then(|request| self.request_of(session, &request, cx));
        let store = store.read(cx);
        let owner = session.read(cx);
        let model = owner.model();
        let updated = store
            .last_worked(session, cx)
            .or_else(|| last_message_at(model))
            .map_or(0, seconds);
        let agent = model.info.agent_id.as_str().to_string();
        let agent_name = agent_display_name(&agent, cx);
        let activity = crate::agents::status::activity(model, &agent_name);
        Some(RemoteSession {
            id: owner.cli_id()?.to_string(),
            agent,
            agent_name,
            project: model.info.cwd.to_string_lossy().into_owned(),
            title: model.info.title.clone().unwrap_or_default(),
            state: match model.status {
                Status::Draft | Status::Idle => SessionState::Idle,
                Status::Starting => SessionState::Starting,
                Status::Working { .. } => SessionState::Working,
                Status::WaitingForUser => SessionState::Waiting,
                Status::Exited { .. } => SessionState::Unloaded,
            },
            activity,
            mode: remote_mode(model.info.current_mode_role()),
            window,
            updated,
            request,
            unseen: store.is_unseen(session.entity_id()),
            context: model.context.map(remote_context),
            model: session_model_name(model),
        })
    }

    /// Every session of every window, the unloaded ones of the pults too.
    fn all_sessions(&mut self, cx: &mut Context<Self>) -> Vec<RemoteSession> {
        let mut all: Vec<RemoteSession> = Vec::new();
        for store in self.live_stores() {
            for session in self.store_sessions(&store, cx) {
                if !all.iter().any(|known| known.id == session.id) {
                    all.push(session);
                }
            }
        }
        all
    }

    /// The session a call names: live in a window, or unloaded in a pult.
    fn find(&self, id: &str, cx: &App) -> Option<Found> {
        let stores = self.live_stores();
        for store in &stores {
            if let Some(session) = store.read(cx).live_session(id, cx)
                && !session.read(cx).is_flow()
            {
                return Some(Found::Live(session));
            }
        }
        for store in stores {
            let saved = store
                .read(cx)
                .console(cx)
                .into_iter()
                .find_map(|item| match item {
                    ConsoleItem::Unloaded(saved) if saved.id == id => Some(saved),
                    _ => None,
                });
            if let Some(saved) = saved {
                return Some(Found::Unloaded(saved, store));
            }
        }
        None
    }

    /// A live session: an unloaded one is resumed first, in its window, its chat out of sight.
    fn live_or_resume(
        &self,
        id: &str,
        cx: &mut Context<Self>,
    ) -> Result<Entity<ClaudeSession>, String> {
        match self.find(id, cx) {
            Some(Found::Live(session)) => Ok(session),
            Some(Found::Unloaded(saved, store)) => {
                let agent_name = agent_display_name(saved.agent_id.as_str(), cx);
                store
                    .update(cx, |store, cx| {
                        store.remote_session(None, Some(&saved), None, cx)
                    })
                    .ok_or_else(|| format!("{agent_name} isn't ready"))
            }
            None => Err(no_session()),
        }
    }

    /// A call on a turn of a live session whose conversation isn't in memory (restored and not
    /// shown yet, or let go out of sight): it is read first, and the call waits for it.
    fn read_first(
        &self,
        call: &RemoteCall,
        cx: &mut Context<Self>,
    ) -> Option<futures::channel::oneshot::Receiver<()>> {
        let id = match call {
            RemoteCall::TurnDiff { session, .. }
            | RemoteCall::CheckRollback { session, .. }
            | RemoteCall::Rollback { session, .. } => session,
            _ => return None,
        };
        let session = self.live(id, cx).ok()?;
        if session.read(cx).has_history() {
            return None;
        }
        Some(session.update(cx, |session, cx| session.when_loaded(cx)))
    }

    fn live(&self, id: &str, cx: &App) -> Result<Entity<ClaudeSession>, String> {
        match self.find(id, cx) {
            Some(Found::Live(session)) => Ok(session),
            Some(Found::Unloaded(..)) => Err("The session is unloaded".into()),
            None => Err(no_session()),
        }
    }

    /// The session's request as a plugin sees it, made once per request.
    fn request_of(
        &mut self,
        session: &Entity<ClaudeSession>,
        request: &str,
        cx: &App,
    ) -> Option<RemoteRequest> {
        let watched = self.sessions.get_mut(&session.entity_id());
        if let Some(known) = watched
            .as_ref()
            .and_then(|watched| watched.request.as_ref())
            .filter(|known| known.id == request)
        {
            return Some(known.clone());
        }
        let model = session.read(cx).model();
        let agent_name = agent_display_name(model.info.agent_id.as_str(), cx);
        let made = remote_request(model.pending(request)?, &model.info.cwd, &agent_name);
        if let Some(watched) = watched {
            watched.request = Some(made.clone());
        }
        Some(made)
    }

    // --- Text and steps as they grow ---

    /// The conversation changed: the text and the steps go out now, or at the pace.
    fn stream(&mut self, key: EntityId, cx: &mut Context<Self>) {
        // Nobody hears the text as it is written: nothing to follow — a plugin that starts
        // watching gets the whole text with the next change.
        let Some(watched) = self.sessions.get_mut(&key) else {
            return;
        };
        // Finish a restored transcript's baseline even if no plugin is watching yet.
        if !watched.baseline && !remote::watching() {
            return;
        }
        if watched.pace.is_some() {
            return;
        }
        let wait = watched
            .streamed
            .map_or(Duration::ZERO, |at| TEXT_PACE.saturating_sub(at.elapsed()));
        if wait.is_zero() {
            return self.flush(key, cx);
        }
        watched.pace = Some(cx.spawn(async move |hub, cx| {
            cx.background_executor().timer(wait).await;
            hub.update(cx, |hub, cx| hub.flush(key, cx)).ok();
        }));
    }

    /// Posts Claude's message and the group of steps as they are now, when they changed.
    fn flush(&mut self, key: EntityId, cx: &mut Context<Self>) {
        let Some(watched) = self.sessions.get_mut(&key) else {
            return;
        };
        watched.pace = None;
        let Some(session) = watched.session.upgrade() else {
            return;
        };
        let session = session.read(cx);
        // A resumed session's transcript is still being read: its history isn't news.
        if session.is_loading() {
            return;
        }
        if watched.loads != session.loads() {
            watched.loads = session.loads();
            watched.baseline = true;
        }
        // A new draft has no CLI id yet. Snapshot it now, or a fast first turn can
        // become the baseline and its images and text will never be posted.
        let model = session.model();
        let allow_images = !session.is_flow() && !session.is_private();
        let text = last_text(model);
        let steps = group_steps(model, session, None);
        if std::mem::take(&mut watched.baseline) {
            watched.text = text.map(|(message, text, _)| PostedText {
                message,
                len: text.len(),
                done: true,
            });
            watched.steps = steps.map(|(start, steps)| {
                let group = watched.number(start);
                (
                    start,
                    RemoteSteps {
                        group,
                        done: true,
                        ..steps
                    },
                )
            });
            watched
                .posted_images
                .extend(completed_generations(model).map(|(id, _)| id));
            return;
        }
        let Some(id) = session.cli_id().map(str::to_string) else {
            return;
        };
        watched.streamed = Some(Instant::now());
        let mut events = Vec::new();
        for (entry_id, images) in
            collect_generated_images(model, &watched.posted_images, allow_images)
        {
            watched.posted_images.insert(entry_id);
            events.push(RemoteEvent::Images {
                session: id.clone(),
                images,
            });
        }
        if let Some((message, text, streaming)) = text {
            let now = PostedText {
                message,
                len: text.len(),
                done: !streaming,
            };
            match watched.text.clone() {
                Some(posted) if posted.message == message => {
                    if posted != now {
                        let number = watched.number(message);
                        events.push(text_event(&id, number, text, !streaming));
                    }
                }
                posted => {
                    // The message before it ended: whole, done.
                    if let Some(before) = posted.filter(|posted| !posted.done)
                        && let Some(text) = text_of(model, before.message)
                    {
                        let number = watched.number(before.message);
                        events.push(text_event(&id, number, text, true));
                    }
                    let number = watched.number(message);
                    events.push(text_event(&id, number, text, !streaming));
                }
            }
            watched.text = Some(now);
        }
        let steps = steps.map(|(start, steps)| {
            let group = watched.number(start);
            (start, RemoteSteps { group, ..steps })
        });
        match (watched.steps.clone(), steps) {
            (Some((start, posted)), Some((now_start, now))) if start == now_start => {
                if posted.summary != now.summary || posted.lines != now.lines {
                    events.push(steps_event(&id, now.clone()));
                    watched.steps = Some((start, now));
                }
            }
            (posted, now) => {
                // The group before ended: as it is in the end (its thinking done), done.
                if let Some((start, posted)) = posted.filter(|(_, posted)| !posted.done) {
                    let last = group_steps(model, session, Some(start)).map(|(_, steps)| steps);
                    let done = RemoteSteps {
                        group: posted.group,
                        done: true,
                        ..last.unwrap_or(posted)
                    };
                    events.push(steps_event(&id, done.clone()));
                    watched.steps = Some((start, done));
                }
                if let Some((start, now)) = now {
                    events.push(steps_event(&id, now.clone()));
                    watched.steps = Some((start, now));
                }
            }
        }
        for event in events {
            post(event);
        }
    }

    // --- Limits and the country check ---

    fn post_limits(&mut self, cx: &App) {
        tell_default_agent(cx);
        for factory in crate::base::agent_registry::all_factories(cx) {
            let desc = factory.descriptor();
            let id = desc.id.as_str();
            let Some(raw) = agents::limits_for(id, cx) else {
                continue;
            };
            let limits = remote_limits(id, &desc.name, raw);
            if self.limits.get(id) != Some(&limits) {
                self.limits.insert(id.to_string(), limits.clone());
                post(RemoteEvent::Limits(limits));
            }
        }
    }

    fn post_region(&mut self, cx: &mut Context<Self>) {
        tell_default_agent(cx);
        for factory in crate::base::agent_registry::enabled_factories(cx) {
            let desc = factory.descriptor();
            let id = desc.id.as_str();
            let state = region_state_for(id, cx);
            if self.regions.get(id) != Some(&state) {
                self.regions.insert(id.to_string(), state.clone());
                post(RemoteEvent::Region(AgentRegion {
                    agent: id.to_string(),
                    agent_name: desc.name.clone(),
                    state,
                }));
            }
        }
    }

    /// Resolves `agent` (or the default enabled agent) and fetches its limits (fresh cache within
    /// a minute, otherwise probing the agent CLI).
    fn limits(
        &mut self,
        agent: Option<String>,
        reply: Sender<RemoteReply>,
        cx: &mut Context<Self>,
    ) {
        let target_id = match agent
            .as_deref()
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .or_else(|| {
                crate::base::agent_registry::default_enabled_factory(cx)
                    .map(|f| f.descriptor().id.as_str().to_string())
            }) {
            Some(id) => id,
            None => {
                let _ = reply.send(RemoteReply::Failed(
                    "No coding agent is turned on in Settings → Agents".into(),
                ));
                return;
            }
        };
        let (tx, rx) = std::sync::mpsc::channel();
        self.fetch_agent_limits(&target_id, tx, cx);
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_spawn(async move { rx.recv_timeout(LIMITS_WAIT) })
                .await;
            let answer = match result {
                Ok(Ok(limits)) => RemoteReply::Limits(limits),
                Ok(Err(error)) => RemoteReply::Failed(error),
                Err(_) => RemoteReply::Failed("The agent didn't answer about its limits".into()),
            };
            let _ = reply.send(answer);
        })
        .detach();
    }

    /// Fetches limits for every enabled agent that supports subscription rate limits, in parallel.
    fn all_limits(&mut self, reply: Sender<RemoteReply>, cx: &mut Context<Self>) {
        let targets: Vec<String> = crate::base::agent_registry::enabled_factories(cx)
            .into_iter()
            .filter(|f| f.capabilities().rate_limits)
            .map(|f| f.descriptor().id.as_str().to_string())
            .collect();
        if targets.is_empty() {
            let _ = reply.send(RemoteReply::AllLimits(Vec::new()));
            return;
        }
        let mut receivers = Vec::with_capacity(targets.len());
        for id in targets {
            let (tx, rx) = std::sync::mpsc::channel();
            self.fetch_agent_limits(&id, tx, cx);
            receivers.push((id, rx));
        }
        cx.spawn(async move |_, cx| {
            let results = cx
                .background_spawn(async move {
                    let mut collected = Vec::new();
                    let mut errors = Vec::new();
                    // One deadline for all: the probes run side by side.
                    let deadline = Instant::now() + LIMITS_WAIT;
                    for (id, rx) in receivers {
                        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                            Ok(Ok(limits)) => collected.push(limits),
                            Ok(Err(err)) => errors.push(format!("{id}: {err}")),
                            Err(_) => {}
                        }
                    }
                    (collected, errors)
                })
                .await;
            let answer = if !results.0.is_empty() || results.1.is_empty() {
                RemoteReply::AllLimits(results.0)
            } else {
                RemoteReply::Failed(results.1.join("\n"))
            };
            let _ = reply.send(answer);
        })
        .detach();
    }

    /// Probes (or returns fresh cached) limits for one `agent_id`.
    pub(in crate::agents::services::hub) fn fetch_agent_limits(
        &mut self,
        agent_id: &str,
        reply: Sender<Result<Limits, String>>,
        cx: &mut Context<Self>,
    ) {
        let Some(factory) = crate::base::agent_registry::factory(agent_id, cx) else {
            let _ = reply.send(Err(format!("Unknown agent \"{agent_id}\"")));
            return;
        };
        let agent_name = factory.descriptor().name.clone();
        if !factory.capabilities().rate_limits {
            let _ = reply.send(Err(format!(
                "{agent_name} doesn't report subscription limits"
            )));
            return;
        }
        if let Some((at, limits)) = agents::latest_limits_for(agent_id, cx)
            && at.elapsed() < LIMITS_FRESH
        {
            let _ = reply.send(Ok(remote_limits(agent_id, &agent_name, limits)));
            return;
        }
        if let Some((_, waiters)) = self.probes.get_mut(agent_id) {
            waiters.push(reply);
            return;
        }
        let ready = self
            .live_stores()
            .iter()
            .any(|store| store.read(cx).is_agent_ready(agent_id));
        if !ready {
            let _ = reply.send(Err(format!("{agent_name} isn't ready")));
            return;
        }
        let agent_settings = crate::base::agent_registry::agent_settings(agent_id, cx);
        let id = agent_id.to_string();
        self.probes
            .insert(id.clone(), (Task::ready(()), vec![reply]));
        region_guard::when_allowed_for(&id, cx, {
            let id = id.clone();
            move |outcome, cx| {
                let Some(hub) = global(cx) else {
                    return;
                };
                hub.update(cx, |hub, cx| match outcome {
                    Ok(()) => {
                        let id_bg = id.clone();
                        let name_bg = agent_name.clone();
                        let name_late = agent_name.clone();
                        let task = cx.spawn(async move |hub, cx| {
                            let fetch = cx.background_spawn(async move {
                                match factory.fetch_limits(&agent_settings) {
                                    Ok(Some(limits)) => Ok(limits),
                                    Ok(None) => {
                                        Err(format!("{name_bg} doesn't know the limits yet"))
                                    }
                                    Err(err) => Err(err.to_string()),
                                }
                            });
                            let timer = cx.background_executor().timer(LIMITS_PROBE_TIMEOUT);
                            let limits = match futures::future::select(fetch, timer).await {
                                futures::future::Either::Left((limits, _)) => limits,
                                futures::future::Either::Right(_) => {
                                    Err(format!("{name_late} didn't answer about its limits"))
                                }
                            };
                            hub.update(cx, |hub, cx| hub.probed_for(&id_bg, limits, cx))
                                .ok();
                        });
                        if let Some((slot, _)) = hub.probes.get_mut(&id) {
                            *slot = task;
                        }
                    }
                    Err(refusal) => hub.probed_for(&id, Err(refusal.message_for(&agent_name)), cx),
                });
            }
        });
    }

    fn probed_for(
        &mut self,
        agent_id: &str,
        limits: Result<RateLimits, String>,
        cx: &mut Context<Self>,
    ) {
        let waiters = self
            .probes
            .remove(agent_id)
            .map(|(_, waiters)| waiters)
            .unwrap_or_default();
        let agent_name = agent_display_name(agent_id, cx);
        let remote = limits
            .as_ref()
            .map(|raw| remote_limits(agent_id, &agent_name, raw))
            .map_err(Clone::clone);
        for reply in waiters {
            let _ = reply.send(remote.clone());
        }
        // The newest now: every window shows them.
        if let Ok(limits) = limits {
            agents::report_limits_for(AgentId::from(agent_id.to_string()), limits, cx);
        }
        cx.notify();
    }

    // --- Calls ---

    pub(in crate::agents::services::hub) fn call(
        &mut self,
        plugin: &str,
        call: RemoteCall,
        reply: Sender<RemoteReply>,
        cx: &mut Context<Self>,
    ) {
        if let Some(read) = self.read_first(&call, cx) {
            let plugin = plugin.to_string();
            cx.spawn(async move |hub, cx| {
                let _ = read.await;
                hub.update(cx, |hub, cx| hub.call(&plugin, call, reply, cx))
                    .ok();
            })
            .detach();
            return;
        }
        let answer = match call {
            RemoteCall::Watch(_) => Ok(RemoteReply::Done),
            RemoteCall::Sessions => Ok(RemoteReply::Sessions(self.all_sessions(cx))),
            RemoteCall::Transcript { session, count } => {
                return self.transcript(&session, count, reply, cx);
            }
            RemoteCall::Send {
                session,
                text,
                images,
            } => self.send(&session, text, &images, cx),
            RemoteCall::Answer {
                session,
                request,
                answer,
            } => self.answer(&session, &request, answer, cx),
            RemoteCall::Interrupt { session } => self.live(&session, cx).map(|session| {
                session.update(cx, |session, cx| session.interrupt(cx));
                RemoteReply::Done
            }),
            RemoteCall::SetMode { session, mode } => self.set_mode(&session, mode, cx),
            RemoteCall::Rename { session, title } => self.rename(&session, &title, cx),
            RemoteCall::Close { session } => self.close(&session, cx),
            RemoteCall::NewSession(new) => return self.new_session(new, reply, cx),
            RemoteCall::TurnDiff { session, turn } => self.turn_diff(&session, turn, cx),
            RemoteCall::CheckRollback { session, turn } => self.check_rollback(&session, turn, cx),
            RemoteCall::Rollback { session, turn } => {
                return self.rollback(&session, turn, reply, cx);
            }
            RemoteCall::Limits { agent } => return self.limits(agent, reply, cx),
            RemoteCall::AllLimits => return self.all_limits(reply, cx),
            RemoteCall::Region { agent, again } => {
                if again {
                    region_guard::check_again(cx);
                }
                let state = match agent.as_deref().map(str::trim).filter(|id| !id.is_empty()) {
                    Some(id) => region_state_for(id, cx),
                    None => region_state(cx),
                };
                Ok(RemoteReply::Region(state))
            }
            RemoteCall::AllRegions { again } => {
                if again {
                    region_guard::check_again(cx);
                }
                let list = crate::base::agent_registry::enabled_factories(cx)
                    .into_iter()
                    .map(|f| {
                        let desc = f.descriptor();
                        AgentRegion {
                            agent: desc.id.as_str().to_string(),
                            agent_name: desc.name.clone(),
                            state: region_state_for(desc.id.as_str(), cx),
                        }
                    })
                    .collect();
                Ok(RemoteReply::AllRegions(list))
            }
            RemoteCall::Projects => Ok(RemoteReply::Projects(projects(cx))),
            RemoteCall::SetAwake(mode) => {
                crate::app::power::set_awake(plugin, mode, cx);
                Ok(RemoteReply::Done)
            }
            RemoteCall::System => Ok(RemoteReply::System(crate::app::power::state())),
        };
        let _ = reply.send(answer.unwrap_or_else(RemoteReply::Failed));
    }

    fn transcript(
        &mut self,
        id: &str,
        count: u32,
        reply: Sender<RemoteReply>,
        cx: &mut Context<Self>,
    ) {
        let count = count as usize;
        let (factory, cwd, agent_settings, saved_id) = match self.find(id, cx) {
            // In memory: as the chat has it. Otherwise read from its transcript file in the
            // background, the chat left as it is (not read into memory for a look from afar).
            Some(Found::Live(session)) => {
                let session = session.read(cx);
                if session.has_history() {
                    let items = transcript_items(&session.model().entries, count);
                    let _ = reply.send(RemoteReply::Transcript(items));
                    return;
                }
                let factory = session.factory().clone();
                let agent_settings =
                    agent_registry::agent_settings(factory.descriptor().id.as_str(), cx);
                let cwd = session.model().info.cwd.clone();
                let saved_id = session.cli_id().unwrap_or_default().to_string();
                (factory, cwd, agent_settings, saved_id)
            }
            Some(Found::Unloaded(saved, store)) => {
                let store = store.read(cx);
                let factory = crate::base::agent_registry::factory(saved.agent_id.as_str(), cx)
                    .unwrap_or_else(|| store.factory().clone());
                let cwd = store.root().map(Path::to_path_buf).unwrap_or_default();
                let agent_settings =
                    agent_registry::agent_settings(factory.descriptor().id.as_str(), cx);
                (factory, cwd, agent_settings, saved.id.clone())
            }
            None => {
                let _ = reply.send(RemoteReply::Failed(no_session()));
                return;
            }
        };
        let read = cx.background_spawn(async move {
            factory
                .load_session(&agent_settings, &cwd, &saved_id)
                .map(|model| transcript_items(&model.entries, count))
                .map_err(|err| err.to_string())
        });
        cx.spawn(async move |_, _| {
            let _ = reply.send(match read.await {
                Ok(items) => RemoteReply::Transcript(items),
                Err(error) => RemoteReply::Failed(error),
            });
        })
        .detach();
    }

    fn send(
        &mut self,
        id: &str,
        text: String,
        images: &[String],
        cx: &mut Context<Self>,
    ) -> Result<RemoteReply, String> {
        let images = images
            .iter()
            .map(|path| read_image(Path::new(path)))
            .collect::<Result<Vec<_>, _>>()?;
        let session = self.live_or_resume(id, cx)?;
        session.update(cx, |session, cx| {
            session.send(
                UserInput {
                    text,
                    images,
                    priority: None,
                },
                cx,
            )
        });
        Ok(RemoteReply::Done)
    }

    fn answer(
        &mut self,
        id: &str,
        request: &str,
        answer: RemoteAnswer,
        cx: &mut Context<Self>,
    ) -> Result<RemoteReply, String> {
        let session = self.live(id, cx)?;
        let pending = session
            .read(cx)
            .model()
            .pending(request)
            .cloned()
            .ok_or_else(|| "The request is gone".to_string())?;
        let answer = flux_answer(&pending, answer)?;
        session.update(cx, |session, cx| session.answer(request, answer, cx));
        Ok(RemoteReply::Done)
    }

    fn set_mode(
        &mut self,
        id: &str,
        mode: RemoteMode,
        cx: &mut Context<Self>,
    ) -> Result<RemoteReply, String> {
        let role = mode_role(mode).ok_or_else(|| "This mode isn't set remotely".to_string())?;
        let session = self.live_or_resume(id, cx)?;
        session.update(cx, |session, cx| session.set_mode_role(role, cx));
        Ok(RemoteReply::Done)
    }

    /// The user's title for the session (an unloaded one resumes for it): Claude Code keeps it, and
    /// its word comes back as the session's title.
    fn rename(
        &mut self,
        id: &str,
        title: &str,
        cx: &mut Context<Self>,
    ) -> Result<RemoteReply, String> {
        let title = title.trim();
        if title.is_empty() {
            return Err("The title is empty".into());
        }
        let session = self.live_or_resume(id, cx)?;
        session.update(cx, |session, cx| session.rename(title.to_string(), cx));
        Ok(RemoteReply::Done)
    }

    /// As the console's Close: a live session ends, and the session leaves «Сейчас» for the history
    /// (the store's list changes: the plugins hear it gone).
    fn close(&mut self, id: &str, cx: &mut Context<Self>) -> Result<RemoteReply, String> {
        let (store, target) = match self.find(id, cx) {
            Some(Found::Live(session)) => {
                let store = self.store_of(session.entity_id()).ok_or_else(no_session)?;
                (store, SessionRef::Live(session))
            }
            Some(Found::Unloaded(saved, store)) => (store, SessionRef::Saved(saved)),
            None => return Err(no_session()),
        };
        store.update(cx, |store, cx| store.close_from_console(&target, cx));
        Ok(RemoteReply::Done)
    }

    /// A new session in the project's window — opened in the background when none has it.
    fn new_session(&mut self, new: NewSession, reply: Sender<RemoteReply>, cx: &mut Context<Self>) {
        // As the windows name their projects (`/tmp` is `/private/tmp` on macOS).
        let root = flux_platform::path_style::canonicalize(Path::new(&new.project))
            .unwrap_or_else(|_| PathBuf::from(&new.project));
        if !root.is_dir() {
            let _ = reply.send(RemoteReply::Failed("No such project folder".into()));
            return;
        }
        let window = crate::workspace::project_window(&root, cx)
            .or_else(|| crate::workspace::open_project_window_in_background(root, cx));
        let store = window.and_then(|window| {
            window
                .read(cx)
                .ok()
                .map(|workspace: &Workspace| workspace.claude.clone())
        });
        let Some(store) = store else {
            let _ = reply.send(RemoteReply::Failed("Couldn't open the project".into()));
            return;
        };
        let target_agent = new
            .agent
            .as_deref()
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .or_else(|| {
                crate::base::agent_registry::default_enabled_factory(cx)
                    .map(|f| f.descriptor().id.as_str().to_string())
            })
            .unwrap_or_else(|| "claude".into());
        // A window just opened looks for the agent CLI first.
        if store.read(cx).is_agent_checking(&target_agent) {
            self.pending_new
                .push((store.entity_id(), target_agent, new, reply));
            return;
        }
        start_new(&store, new, reply, cx);
    }

    /// The window's agent check answered: the new sessions that waited for it start.
    fn start_waiting(&mut self, store: &Entity<ClaudeStore>, cx: &mut Context<Self>) {
        let id = store.entity_id();
        let ready: Vec<_> = self
            .pending_new
            .extract_if(.., |(known, agent, ..)| {
                *known == id && !store.read(cx).is_agent_checking(agent)
            })
            .collect();
        for (_, _, new, reply) in ready {
            start_new(store, new, reply, cx);
        }
    }

    fn turn_diff(
        &mut self,
        id: &str,
        turn: Option<u32>,
        cx: &mut Context<Self>,
    ) -> Result<RemoteReply, String> {
        let session = self.live(id, cx)?;
        let model = session.read(cx).model();
        let end = turn_end(model, turn)?;
        let cwd = &model.info.cwd;
        let mut diff = String::new();
        for file in model.turn_restores(end) {
            let after = file
                .after
                .clone()
                .or_else(|| std::fs::read_to_string(&file.path).ok())
                .unwrap_or_default();
            diff.push_str(&crate::git::commit_panel::unified_diff(
                &relative(&file.path, cwd),
                file.before.as_deref().unwrap_or(""),
                &after,
            ));
        }
        Ok(RemoteReply::Text(diff))
    }

    fn check_rollback(
        &mut self,
        id: &str,
        turn: Option<u32>,
        cx: &mut Context<Self>,
    ) -> Result<RemoteReply, String> {
        let session = self.live(id, cx)?;
        let model = session.read(cx).model();
        let end = turn_end(model, turn)?;
        let cwd = &model.info.cwd;
        let files = crate::agents::turns::to_restore(model.turn_restores(end));
        Ok(RemoteReply::Rollback(RollbackCheck {
            files: files.iter().map(|file| relative(&file.path, cwd)).collect(),
            changed_since: files
                .iter()
                .filter(|file| crate::agents::turns::changed_since(file))
                .map(|file| relative(&file.path, cwd))
                .collect(),
            created: files
                .iter()
                .filter(|file| file.before.is_none())
                .map(|file| relative(&file.path, cwd))
                .collect(),
        }))
    }

    /// Rolls the turn back without Flux's dialog (the plugin asked its user): the chat's rollback.
    fn rollback(
        &mut self,
        id: &str,
        turn: Option<u32>,
        reply: Sender<RemoteReply>,
        cx: &mut Context<Self>,
    ) {
        let files = self.live(id, cx).and_then(|session| {
            let model = session.read(cx).model();
            let end = turn_end(model, turn)?;
            Ok((
                session.clone(),
                crate::agents::turns::to_restore(model.turn_restores(end)),
            ))
        });
        let (session, files) = match files {
            Ok(found) => found,
            Err(error) => {
                let _ = reply.send(RemoteReply::Failed(error));
                return;
            }
        };
        if files.is_empty() {
            let _ = reply.send(RemoteReply::Done);
            return;
        }
        let jobs = crate::agents::turns::restore_jobs(&files);
        let paths: Vec<PathBuf> = files.into_iter().map(|file| file.path).collect();
        cx.spawn(async move |_, cx| {
            let errors = cx
                .background_spawn(async move { crate::git::commit_panel::restore_originals(&jobs) })
                .await;
            session
                .update(cx, |session, cx| session.files_restored(paths, cx))
                .ok();
            let _ = reply.send(if errors.is_empty() {
                RemoteReply::Done
            } else {
                RemoteReply::Failed(errors.join("\n"))
            });
        })
        .detach();
    }
}
