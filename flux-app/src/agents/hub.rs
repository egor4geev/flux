//! The hub of Claude for remote work (API 0.6, the bot's part 1): every Claude session of every
//! window — and the unloaded ones of the pults — under the CLI's session id, for the plugins with
//! the `claude-remote` permission ([`flux_plugin::claude_remote`]). It carries out their calls
//! ([`handle`]) with the sessions' own methods, the ones the chat and the pult use, and tells the
//! plugins that watch what happens in the sessions ([`remote::broadcast`]).
//!
//! The hub is one for the app (a global entity). It follows every window's [`ClaudeStore`] (made
//! and gone with its window) and every session in it. What a plugin sees of a session
//! ([`RemoteSession`]) is posted again only when it changed — compared with what was posted last,
//! at the session's and the store's events, never per frame. Claude's text and the groups of its
//! steps go out as they grow, at most [`TEXT_PACE`] apart per session; requests, answers, turn ends
//! and failures at once. Nothing polls: with nothing happening the hub does nothing.
//!
//! Requests read as the chat's cards (their titles, «allow …» rows, the edit's diff) and answers go
//! the cards' way ([`crate::agents::cards`]); a turn's rollback is the chat's without its dialog
//! ([`crate::agents::turns`]): the plugin asks its user first. A session a plugin starts or resumes
//! gets its chat tab out of sight, in its project's window — opened in the background when no window
//! has the project. The computer's power, sleep and screen lock are [`crate::app::power`]'s.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant, SystemTime};

use flux_agent::{
    AgentIcon, AgentId, Answer, ContextUsage, EntryId, EntryKind, ImageAttachment, LimitStatus,
    ModeRole, Notice, Pending, PendingKind, PermissionOptionKind, RateLimits, SavedSession,
    Session, Status, ToolCall, ToolEntry, ToolState, UserInput,
};
use flux_plugin::claude_remote::{
    self as remote, AgentInfo, AgentRegion, AgentsCall, AgentsReply, AwakeMode, Limits, NewSession,
    PermissionRequest, RegionState, RemoteAnswer, RemoteCall, RemoteContext, RemoteEvent,
    RemoteImage, RemoteMode, RemoteProject, RemoteQuestion, RemoteReply, RemoteRequest,
    RemoteSession, RemoteSteps, RequestKind, RollbackCheck, SessionState, TranscriptItem, TurnFile,
    TurnSummary, UsageGroup,
};
use futures::channel::oneshot;
use gpui::{App, AppContext, Context, Entity, EntityId, Global, Subscription, Task, WeakEntity};

use crate::agents::console::SessionRef;
use crate::agents::session::{Attachment, ClaudeSession, SessionDraft, SessionEvent};
use crate::agents::transcript::Item;
use crate::agents::{self, ClaudeStore, ClaudeStoreEvent, CliState, ConsoleItem, LatestLimits};
use crate::base::region_guard::{self, Verdict};
use crate::plugins::{PluginStore, PluginStoreEvent};
use crate::{base::agent_registry, workspace::Workspace};

/// Claude's text and steps go out at most this often per session while they grow: about four a
/// second.
const TEXT_PACE: Duration = Duration::from_millis(250);
/// The newest limits answer a plugin as they are this long; older ones — the CLI is asked again:
/// they change with no session of Flux running (Claude elsewhere, a window that reset), and a
/// session reports them only when a share moves.
const LIMITS_FRESH: Duration = Duration::from_secs(60);
/// An agent's limits probe that hasn't answered by then fails: its waiters get an answer and the
/// next call probes anew (`agy -p /usage` hangs while signed out).
const LIMITS_PROBE_TIMEOUT: Duration = Duration::from_secs(30);
/// A plugin waits for limits at most this long, the country check before the probe included.
const LIMITS_WAIT: Duration = Duration::from_secs(45);
/// An edit's diff in a request, at most: a phone shows the start, the chat has the rest.
const REQUEST_DIFF_LINES: usize = 40;
/// A picture larger than this isn't sent (as the chat's field: the CLI scales the rest).
const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;

struct GlobalHub(Entity<ClaudeHub>);

impl Global for GlobalHub {}

type LimitsProbe = (Task<()>, Vec<Sender<Result<Limits, String>>>);

pub(crate) struct ClaudeHub {
    stores: Vec<FollowedStore>,
    /// The sessions followed, by entity.
    sessions: HashMap<EntityId, Watched>,
    /// What was last posted of each session, by its id, with the store it is in: a change posts it
    /// again, a session no store lists any more is gone.
    posted: HashMap<String, (EntityId, RemoteSession)>,
    /// The limits last posted, per agent id.
    limits: HashMap<String, Limits>,
    /// In-flight limits probes, per agent id.
    probes: HashMap<String, LimitsProbe>,
    /// New sessions waiting for their window's agent check (a window just opened).
    pending_new: Vec<(EntityId, String, NewSession, Sender<RemoteReply>)>,
    /// The country check as last posted, per agent id.
    regions: HashMap<String, RegionState>,
    /// Snapshot of `agents.list-agents()` last broadcast to plugins.
    agents_snapshot: Vec<AgentInfo>,
    _region: Option<Subscription>,
    /// New limits (a session of any window, the probe): the plugins hear them.
    _limits: Subscription,
    /// Settings changes (`agents.default`, enabled flags): plugins hear `agents-changed`.
    _settings: Subscription,
}

struct FollowedStore {
    store: WeakEntity<ClaudeStore>,
    _subscriptions: [Subscription; 2],
}

/// The numbers of Claude's messages and step groups for the plugins: one counter for the app, so a
/// session resumed in a new entity (whose entries count from 1 again) never repeats one.
static NEXT_NUMBER: AtomicU64 = AtomicU64::new(1);

/// A session the hub follows.
struct Watched {
    session: WeakEntity<ClaudeSession>,
    store: EntityId,
    _subscription: Subscription,
    /// Claude's message last posted (or there when the session came: not news).
    text: Option<PostedText>,
    /// The group of steps last posted, and the entry it starts at.
    steps: Option<(EntryId, RemoteSteps)>,
    /// What the session had before the hub saw it isn't news: set once its transcript is read.
    baseline: bool,
    /// The session's reads of its transcript as of the last post: a new read (the conversation
    /// let go out of sight, then shown) renumbers the entries — nothing in it is news either.
    loads: u32,
    /// A post of the text and steps waits for the pace.
    pace: Option<Task<()>>,
    streamed: Option<Instant>,
    /// The session's request as last made: an edit's diff isn't worked out again.
    request: Option<RemoteRequest>,
    /// The plugins' numbers of the entries posted (messages, the first steps of groups).
    numbers: HashMap<EntryId, u64>,
    /// Completed image-generation entries already posted (or present at baseline) so resumed
    /// sessions never re-send historical images to remote watchers.
    posted_images: HashSet<EntryId>,
}

impl Watched {
    /// The plugins' number of an entry: the same each time.
    fn number(&mut self, entry: EntryId) -> u64 {
        *self
            .numbers
            .entry(entry)
            .or_insert_with(|| NEXT_NUMBER.fetch_add(1, Ordering::Relaxed))
    }
}

#[derive(Debug, Clone, PartialEq)]
struct PostedText {
    message: EntryId,
    len: usize,
    done: bool,
}

/// A session a call names.
enum Found {
    Live(Entity<ClaudeSession>),
    Unloaded(SavedSession, Entity<ClaudeStore>),
}

/// Starts the hub: it follows the windows' Claude stores, the country check, the power and the
/// screen lock.
pub(crate) fn init(cx: &mut App) {
    let hub = cx.new(ClaudeHub::new);
    cx.set_global(GlobalHub(hub.clone()));
    cx.observe_new({
        let hub = hub.clone();
        move |_: &mut ClaudeStore, _, cx: &mut Context<ClaudeStore>| {
            let store = cx.entity();
            hub.update(cx, |hub, cx| hub.follow(store, cx));
        }
    })
    .detach();
    // A plugin that stops (turned off, removed, failed) no longer keeps the computer awake.
    cx.observe_new(
        move |_: &mut PluginStore, _, cx: &mut Context<PluginStore>| {
            let plugins = cx.entity();
            hub.update(cx, |_, cx| {
                cx.subscribe(&plugins, |_, _, event: &PluginStoreEvent, cx| {
                    if let PluginStoreEvent::PluginStopped(plugin) = event {
                        crate::app::power::set_awake(plugin, AwakeMode::Off, cx);
                    }
                })
                .detach()
            });
        },
    )
    .detach();
    crate::app::power::init(cx);
}

fn global(cx: &App) -> Option<Entity<ClaudeHub>> {
    cx.try_global::<GlobalHub>().map(|global| global.0.clone())
}

/// Carries out a plugin's call (the host has checked the permission) and replies.
pub(crate) fn handle(plugin: &str, call: RemoteCall, reply: Sender<RemoteReply>, cx: &mut App) {
    #[cfg(feature = "scenario")]
    if crate::agents::hub_fake::enabled() {
        return crate::agents::hub_fake::handle(plugin, call, reply, cx);
    }
    match global(cx) {
        Some(hub) => hub.update(cx, |hub, cx| hub.call(plugin, call, reply, cx)),
        None => {
            let _ = reply.send(RemoteReply::Failed("Flux isn't ready".into()));
        }
    }
}

/// Carries out a plugin's `agents` call (API 0.7; no special permission) and replies.
pub(crate) fn handle_agents(call: AgentsCall, reply: Sender<AgentsReply>, cx: &mut App) {
    #[cfg(feature = "scenario")]
    if crate::agents::hub_fake::enabled() {
        return crate::agents::hub_fake::handle_agents(call, reply);
    }
    let answer = match call {
        AgentsCall::Default => {
            let default = agents_list(cx).into_iter().find(|agent| agent.is_default);
            AgentsReply::Default(default)
        }
        AgentsCall::List => AgentsReply::List(agents_list(cx)),
        AgentsCall::OpenSettings => {
            let target = cx
                .active_window()
                .into_iter()
                .chain(cx.windows())
                .find_map(|window| window.downcast::<Workspace>());
            if let Some(window) = target {
                let _ = window.update(cx, |workspace, window, cx| {
                    crate::frame::settings_view::open(
                        workspace,
                        crate::frame::settings_view::Section::Claude,
                        window,
                        cx,
                    );
                });
            }
            AgentsReply::Done
        }
    };
    let _ = reply.send(answer);
}

/// Current snapshot of every registered coding agent for `agents` API 0.7.
pub(crate) fn agents_list(cx: &App) -> Vec<AgentInfo> {
    let stores: Vec<Entity<ClaudeStore>> = global(cx)
        .map(|hub| hub.read(cx).live_stores())
        .unwrap_or_default();
    agents_list_from_stores(&stores, cx)
}

/// Tells the plugins' host which agent is the default one before limits or a country check go
/// out: plugins built for 0.6 hear only its, as Claude's.
fn tell_default_agent(cx: &App) {
    let default = crate::base::agent_registry::default_enabled_factory(cx);
    flux_plugin::claude_remote::set_default_agent(
        default
            .as_ref()
            .map(|factory| factory.descriptor().id.as_str()),
    );
}

fn agents_list_from_stores(stores: &[Entity<ClaudeStore>], cx: &App) -> Vec<AgentInfo> {
    let default_id = crate::base::agent_registry::default_enabled_factory(cx)
        .map(|f| f.descriptor().id.as_str().to_string());
    crate::base::agent_registry::all_factories(cx)
        .into_iter()
        .map(|factory| {
            let desc = factory.descriptor();
            let id = desc.id.as_str();
            let config = crate::base::settings::agent_config(id, cx);
            let enabled = config.enabled;
            let ready = if stores.is_empty() {
                crate::agents::cached_agent_state(id, config.path.as_deref())
                    .is_some_and(|s| matches!(s.cli, CliState::Ready { .. }))
            } else {
                stores.iter().any(|store| store.read(cx).is_agent_ready(id))
            };
            AgentInfo {
                id: id.to_string(),
                name: desc.name.clone(),
                full_name: desc.full_name.clone(),
                icon: agent_icon_str(&desc.icon).to_string(),
                enabled,
                ready,
                is_default: default_id.as_deref() == Some(id),
                supports_limits: factory.capabilities().rate_limits,
            }
        })
        .collect()
}

fn agent_icon_str(icon: &AgentIcon) -> &str {
    match icon {
        AgentIcon::Claude => "claude",
        AgentIcon::ChatGpt => "chatgpt",
        AgentIcon::Gemini => "gemini",
        AgentIcon::Custom(name) => name.as_str(),
    }
}

fn agent_display_name(agent_id: &str, cx: &App) -> String {
    crate::base::agent_registry::descriptor(agent_id, cx)
        .map(|d| d.name)
        .unwrap_or_else(|| {
            if agent_id.is_empty() {
                "Claude".into()
            } else {
                agent_id.to_string()
            }
        })
}

/// The user chose a plugin's action at a session in the pult: only that plugin hears it.
pub(crate) fn run_action(plugin: &str, session: String, action: String) {
    post_to(plugin, RemoteEvent::Action { session, action });
}

/// Triggers a non-blocking background limits probe for `agent_id` if no cached snapshot exists
/// or the latest snapshot is older than `max_age`.
pub(crate) fn refresh_limits_if_stale(agent_id: &str, max_age: Duration, cx: &mut App) {
    if let Some((at, _)) = agents::latest_limits_for(agent_id, cx)
        && at.elapsed() < max_age
    {
        return;
    }
    let Some(hub) = global(cx) else {
        return;
    };
    let (tx, _rx) = std::sync::mpsc::channel();
    hub.update(cx, |hub, cx| hub.fetch_agent_limits(agent_id, tx, cx));
}

/// Posts an event to the plugins that watch (the power's too, [`crate::app::power`]).
pub(crate) fn post(event: RemoteEvent) {
    #[cfg(feature = "scenario")]
    log_event(None, &event);
    remote::broadcast(event);
}

fn post_to(plugin: &str, event: RemoteEvent) {
    #[cfg(feature = "scenario")]
    log_event(Some(plugin), &event);
    remote::send_to(plugin, event);
}

impl ClaudeHub {
    fn new(cx: &mut Context<Self>) -> Self {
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
    fn follow(&mut self, store: Entity<ClaudeStore>, cx: &mut Context<Self>) {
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

    fn live_stores(&self) -> Vec<Entity<ClaudeStore>> {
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
    fn fetch_agent_limits(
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

    fn call(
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

/// Starts a plugin's new session in the store's window, its chat out of sight, and replies its id.
fn start_new(
    store: &Entity<ClaudeStore>,
    new: NewSession,
    reply: Sender<RemoteReply>,
    cx: &mut App,
) {
    let images = match new
        .images
        .iter()
        .map(|path| read_image(Path::new(path)))
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(images) => images,
        Err(error) => {
            let _ = reply.send(RemoteReply::Failed(error));
            return;
        }
    };
    let agent_req = new
        .agent
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty());
    let agent_name = agent_req
        .map(|id| agent_display_name(id, cx))
        .or_else(|| crate::base::agent_registry::default_agent_name(cx))
        .unwrap_or_else(|| "Agent".into());
    let mode = mode_role(new.mode);
    if let Some(id) = agent_req
        && !crate::base::agent_registry::agent_settings(id, cx).enabled
    {
        let _ = reply.send(RemoteReply::Failed(format!(
            "{agent_name} is turned off in Settings → Agents"
        )));
        return;
    }
    let Some(session) = store.update(cx, |store, cx| {
        store.remote_session(agent_req, None, mode, cx)
    }) else {
        let _ = reply.send(RemoteReply::Failed(format!("{agent_name} isn't ready")));
        return;
    };
    let attachments: Vec<Attachment> = new
        .attachments
        .into_iter()
        .map(|(label, markdown)| Attachment { label, markdown })
        .collect();
    session.update(cx, |session, cx| {
        if let Some(title) = new.title.filter(|title| !title.trim().is_empty()) {
            session.set_title_hint(title.clone());
            session.rename(title, cx);
        }
        match new.prompt.filter(|prompt| !prompt.trim().is_empty()) {
            Some(prompt) => {
                let text = crate::agents::session::with_attachments(&attachments, &prompt);
                session.send(
                    UserInput {
                        text,
                        images,
                        priority: None,
                    },
                    cx,
                );
            }
            // Nothing to send: the chips wait in the chat's field; start ACP if no id yet so
            // remote work gets a persistent session id right away.
            None => {
                session.set_draft(SessionDraft {
                    prompt: None,
                    attachments,
                });
                if session.cli_id().is_none() {
                    session.ensure_started(cx);
                }
            }
        }
    });
    if let Some(id) = session.read(cx).cli_id() {
        let _ = reply.send(RemoteReply::Session(id.to_string()));
        return;
    }
    // ACP agents (Gemini) assign their conversation id on `session/new`: wait for it so the
    // remote plugin binds to the real persistent id.
    let (tx, rx) = oneshot::channel::<Result<String, String>>();
    let tx = Rc::new(RefCell::new(Some(tx)));
    let subscription = cx.subscribe(&session, move |session, event: &SessionEvent, cx| {
        let outcome = if let Some(id) = session.read(cx).cli_id() {
            Some(Ok(id.to_string()))
        } else if matches!(event, SessionEvent::Exited) {
            Some(Err(format!(
                "{agent_name} stopped before starting the session"
            )))
        } else {
            None
        };
        if let Some(outcome) = outcome
            && let Some(tx) = tx.borrow_mut().take()
        {
            let _ = tx.send(outcome);
        }
    });
    cx.spawn(async move |cx| {
        let timer = cx.background_executor().timer(Duration::from_secs(20));
        let answer = match futures::future::select(rx, timer).await {
            futures::future::Either::Left((Ok(Ok(id)), _)) => RemoteReply::Session(id),
            futures::future::Either::Left((Ok(Err(err)), _)) => RemoteReply::Failed(err),
            _ => session
                .read_with(cx, |s, _| s.cli_id().map(str::to_string))
                .ok()
                .flatten()
                .map(RemoteReply::Session)
                .unwrap_or_else(|| {
                    RemoteReply::Failed("Timed out waiting for agent session id".into())
                }),
        };
        drop(subscription);
        let _ = reply.send(answer);
    })
    .detach();
}

// --- Conversions ---

fn no_session() -> String {
    "No such session".into()
}

fn seconds(at: SystemTime) -> i64 {
    at.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

/// A path for a plugin: relative to the project when inside it.
fn relative(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

fn remote_mode(role: ModeRole) -> RemoteMode {
    match role {
        ModeRole::Default => RemoteMode::Ask,
        ModeRole::AcceptEdits => RemoteMode::AcceptEdits,
        ModeRole::Plan => RemoteMode::Plan,
        ModeRole::BypassPermissions => RemoteMode::Bypass,
        ModeRole::DontAsk | ModeRole::Auto | ModeRole::Custom => RemoteMode::Other,
    }
}

/// The agent mode role of a plugin's remote mode; `Other` isn't set remotely.
fn mode_role(mode: RemoteMode) -> Option<ModeRole> {
    match mode {
        RemoteMode::Ask => Some(ModeRole::Default),
        RemoteMode::AcceptEdits => Some(ModeRole::AcceptEdits),
        RemoteMode::Plan => Some(ModeRole::Plan),
        RemoteMode::Bypass => Some(ModeRole::BypassPermissions),
        RemoteMode::Other => None,
    }
}

fn remote_context(ctx: ContextUsage) -> RemoteContext {
    RemoteContext {
        used: ctx.used,
        max: ctx.max,
        percent: (ctx.fraction() * 100.0).round().clamp(0.0, 100.0) as u8,
    }
}

fn session_model_name(model: &Session) -> Option<String> {
    let active = model.info.model.as_deref()?;
    if let Some(found) = model
        .models
        .iter()
        .find(|m| m.id == active || m.resolved.as_deref() == Some(active))
    {
        return Some(found.display_name.clone());
    }
    Some(active.to_string())
}

/// An unloaded session of a pult: what its transcript's listing knows.
fn unloaded_session(saved: &SavedSession, root: Option<&Path>, cx: &App) -> RemoteSession {
    let agent = saved.agent_id.as_str().to_string();
    let agent_name = agent_display_name(&agent, cx);
    RemoteSession {
        id: saved.id.clone(),
        agent,
        agent_name,
        project: root
            .map(|root| root.to_string_lossy().into_owned())
            .unwrap_or_default(),
        title: saved.title.clone(),
        state: SessionState::Unloaded,
        activity: String::new(),
        mode: RemoteMode::Ask,
        window: None,
        updated: seconds(saved.modified),
        request: None,
        unseen: false,
        context: None,
        model: None,
    }
}

/// When the user last wrote in the session.
fn last_message_at(model: &Session) -> Option<SystemTime> {
    model
        .entries
        .iter()
        .rev()
        .find_map(|entry| match &entry.kind {
            EntryKind::User(user) => user.at,
            _ => None,
        })
}

/// A question of the session as a plugin sees it: as its card shows it.
pub(crate) fn remote_request(pending: &Pending, cwd: &Path, agent_name: &str) -> RemoteRequest {
    let kind = match &pending.kind {
        PendingKind::Questions(questions) => RequestKind::Questions(
            questions
                .iter()
                .map(|question| RemoteQuestion {
                    question: question.question.clone(),
                    header: question.header.clone(),
                    options: question
                        .options
                        .iter()
                        .map(|option| (option.label.clone(), option.description.clone()))
                        .collect(),
                    multi_select: question.multi_select,
                })
                .collect(),
        ),
        PendingKind::Plan { plan, .. } => RequestKind::Plan(plan.clone()),
        PendingKind::Tool | PendingKind::Edit(_) => {
            let edit = matches!(pending.kind, PendingKind::Edit(_));
            let (subject, diff) = match &pending.kind {
                PendingKind::Edit(proposal) => (
                    Some(relative(&proposal.path, cwd)),
                    proposal.proposed.as_ref().ok().map(|proposed| {
                        short_diff(
                            &crate::git::commit_panel::unified_diff(
                                &relative(&proposal.path, cwd),
                                proposal.original.as_deref().unwrap_or(""),
                                proposed,
                            ),
                            REQUEST_DIFF_LINES,
                        )
                    }),
                ),
                _ => (crate::agents::cards::tool_details(pending, cwd).0, None),
            };
            let choices = if pending.suppress_always_allow {
                Vec::new()
            } else if !pending.suggestions.is_empty() {
                pending
                    .suggestions
                    .iter()
                    .enumerate()
                    .filter_map(|(index, suggestion)| {
                        // The card's label marks code with backticks; a plugin's button is
                        // plain text.
                        crate::agents::cards::suggestion_label(suggestion, cwd, edit)
                            .map(|label| (index.to_string(), label.replace('`', "")))
                    })
                    .collect()
            } else {
                // ACP agents expose persistent allow choices via `permission_options`.
                pending
                    .permission_options
                    .iter()
                    .filter(|opt| opt.kind == PermissionOptionKind::AllowAlways)
                    .map(|opt| {
                        let name = crate::i18n::tr(&opt.name).to_string();
                        (format!("opt:{}", opt.option_id), name)
                    })
                    .collect()
            };
            RequestKind::Permission(PermissionRequest {
                title: crate::agents::cards::request_title_for(pending, agent_name),
                tool: pending.tool.clone(),
                subject,
                diff,
                choices,
            })
        }
    };
    RemoteRequest {
        id: pending.id.clone(),
        kind,
    }
}

/// A unified diff cut after `max` lines (with a line that says how many more).
fn short_diff(diff: &str, max: usize) -> String {
    let lines: Vec<&str> = diff.lines().collect();
    if lines.len() <= max {
        return diff.to_string();
    }
    let mut short = lines[..max].join("\n");
    short.push_str(&format!("\n… {} more lines\n", lines.len() - max));
    short
}

/// A plugin's answer as the card would give it.
pub(crate) fn flux_answer(pending: &Pending, answer: RemoteAnswer) -> Result<Answer, String> {
    let permission = matches!(pending.kind, PendingKind::Tool | PendingKind::Edit(_));
    match (&pending.kind, answer) {
        (_, RemoteAnswer::Allow { choice }) if permission => match choice {
            None => Ok(Answer::Allow {
                remember: Vec::new(),
            }),
            Some(choice) => {
                if let Some(option_id) = choice.strip_prefix("opt:") {
                    if !pending.suppress_always_allow
                        && pending
                            .permission_options
                            .iter()
                            .any(|opt| opt.option_id == option_id)
                    {
                        return Ok(Answer::ChooseOption {
                            option_id: option_id.to_string(),
                        });
                    }
                    return Err("No such choice".into());
                }
                let suggestion = choice
                    .parse::<usize>()
                    .ok()
                    .filter(|_| !pending.suppress_always_allow)
                    .and_then(|index| pending.suggestions.get(index))
                    .ok_or_else(|| "No such choice".to_string())?;
                Ok(Answer::Allow {
                    remember: vec![suggestion.clone()],
                })
            }
        },
        (
            PendingKind::Tool | PendingKind::Edit(_) | PendingKind::Questions(_),
            RemoteAnswer::Deny { message },
        ) => Ok(crate::agents::cards::deny(&message)),
        (PendingKind::Questions(questions), RemoteAnswer::Answers(answers)) => Ok(Answer::Answers(
            questions
                .iter()
                .enumerate()
                .map(|(index, question)| {
                    let parts: Vec<&str> = answers
                        .get(index)
                        .into_iter()
                        .flatten()
                        .map(|part| part.trim())
                        .filter(|part| !part.is_empty())
                        .collect();
                    (question.question.clone(), parts.join(", "))
                })
                .collect(),
        )),
        (PendingKind::Plan { .. }, RemoteAnswer::ApprovePlan { accept_edits }) => {
            Ok(Answer::ApprovePlan { accept_edits })
        }
        (PendingKind::Plan { .. }, RemoteAnswer::KeepPlanning(feedback)) => {
            Ok(crate::agents::cards::keep_planning(&feedback))
        }
        _ => Err("The answer doesn't fit the request".into()),
    }
}

/// The last turn's end (a `TurnEnd` entry), or the `turn`th one (from 1).
fn turn_end(model: &Session, turn: Option<u32>) -> Result<EntryId, String> {
    let ends: Vec<EntryId> = model
        .entries
        .iter()
        .filter(|entry| matches!(entry.kind, EntryKind::TurnEnd(_)))
        .map(|entry| entry.id)
        .collect();
    match turn {
        None => ends.last(),
        Some(turn) => (turn as usize)
            .checked_sub(1)
            .and_then(|index| ends.get(index)),
    }
    .copied()
    .ok_or_else(|| "No such turn".to_string())
}

/// What the turn that just ended did.
pub(crate) fn turn_summary(model: &Session, is_error: bool) -> Option<TurnSummary> {
    let entries = &model.entries;
    let end = entries
        .iter()
        .rposition(|entry| matches!(entry.kind, EntryKind::TurnEnd(_)))?;
    let EntryKind::TurnEnd(summary) = &entries[end].kind else {
        return None;
    };
    let start = entries[..end]
        .iter()
        .rposition(|entry| matches!(entry.kind, EntryKind::TurnEnd(_)))
        .map_or(0, |index| index + 1);
    let turn = entries
        .iter()
        .filter(|entry| matches!(entry.kind, EntryKind::TurnEnd(_)))
        .count() as u32;
    let cwd = &model.info.cwd;
    let text = entries[start..end]
        .iter()
        .rev()
        .find_map(|entry| match &entry.kind {
            EntryKind::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_default();
    Some(TurnSummary {
        turn,
        files: model
            .turn_changes(entries[end].id)
            .into_iter()
            .map(|file| TurnFile {
                path: relative(&file.path, cwd),
                added: file.added as u32,
                removed: file.removed as u32,
                created: file.created,
            })
            .collect(),
        failed: is_error || summary.is_error,
        text,
        seconds: summary.duration.as_secs() as u32,
        context: model.context.map(remote_context),
    })
}

/// Why the process stopped, when it failed: its last lines, as the chat's error card shows them.
fn exit_error(model: &Session, agent_name: &str) -> Option<String> {
    let Status::Exited { code } = model.status else {
        return None;
    };
    if code == Some(0) {
        return None;
    }
    let stderr = model
        .entries
        .iter()
        .rev()
        .find_map(|entry| match &entry.kind {
            EntryKind::Notice(Notice::Exited { stderr, .. }) => Some(stderr.join("\n")),
            _ => None,
        })
        .filter(|stderr| !stderr.trim().is_empty());
    Some(stderr.unwrap_or_else(|| match code {
        Some(code) => format!("{agent_name} stopped (exit code {code})"),
        None => format!("{agent_name} stopped"),
    }))
}

/// Claude's newest message: its entry, text, and whether it is still being written.
fn last_text(model: &Session) -> Option<(EntryId, &str, bool)> {
    model
        .entries
        .iter()
        .rev()
        .find_map(|entry| match &entry.kind {
            EntryKind::Text { text, streaming } => Some((entry.id, text.as_str(), *streaming)),
            _ => None,
        })
}

fn text_of(model: &Session, message: EntryId) -> Option<&str> {
    model.entries.iter().find_map(|entry| match &entry.kind {
        EntryKind::Text { text, .. } if entry.id == message => Some(text.as_str()),
        _ => None,
    })
}

fn text_event(session: &str, message: u64, text: &str, done: bool) -> RemoteEvent {
    RemoteEvent::Text {
        session: session.to_string(),
        message,
        text: text.to_string(),
        done,
    }
}

fn steps_event(session: &str, steps: RemoteSteps) -> RemoteEvent {
    RemoteEvent::Steps {
        session: session.to_string(),
        steps,
    }
}

/// Historical generations are marked by id without copying their image bytes.
fn completed_generations(model: &Session) -> impl Iterator<Item = (EntryId, &ToolEntry)> {
    model.entries.iter().filter_map(|entry| {
        let EntryKind::Tool(tool) = &entry.kind else {
            return None;
        };
        (matches!(tool.call, ToolCall::ImageGeneration { .. }) && tool.state == ToolState::Done)
            .then_some((entry.id, tool.as_ref()))
    })
}

/// Collects newly completed generated images from non-private, non-flow sessions for Plugin API
/// 0.11 (`agent-images`). User attachments, non-generation tool media (such as `fluxgram_view_media`),
/// failed steps, already-posted entries, and private sessions are excluded (ADR-046).
fn collect_generated_images(
    model: &Session,
    already_posted: &HashSet<EntryId>,
    allow_images: bool,
) -> Vec<(EntryId, Vec<RemoteImage>)> {
    if !allow_images {
        return Vec::new();
    }
    let mut batches = Vec::new();
    for (entry_id, tool) in completed_generations(model) {
        if already_posted.contains(&entry_id) {
            continue;
        }
        let ToolCall::ImageGeneration {
            prompt,
            revised_prompt,
            ..
        } = &tool.call
        else {
            continue;
        };
        let Some(result) = tool.result.as_ref().filter(|r| !r.is_error) else {
            continue;
        };
        let caption_text = {
            let p = prompt.trim();
            if !p.is_empty() {
                Some(p.to_string())
            } else {
                revised_prompt
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            }
        };
        let images: Vec<RemoteImage> = result
            .images
            .iter()
            .enumerate()
            .filter(|(_, img)| !img.data.is_empty())
            .map(|(idx, img)| {
                let media_type = if img.media_type.trim().is_empty() {
                    "image/png".to_string()
                } else {
                    img.media_type.clone()
                };
                RemoteImage {
                    filename: Some(crate::agents::transcript::tool_image_filename(
                        tool,
                        idx,
                        &media_type,
                    )),
                    caption: if idx == 0 { caption_text.clone() } else { None },
                    media_type,
                    data: img.data.to_vec(),
                }
            })
            .collect();
        if !images.is_empty() {
            batches.push((entry_id, images));
        }
    }
    batches
}

/// A group of steps as the chat groups them — the one the conversation ends with, or the one that
/// starts at the entry `at` — with the entry it starts at (a group needs a tool among its steps:
/// thinking alone is the session's activity).
fn group_steps(
    model: &Session,
    session: &ClaudeSession,
    at: Option<EntryId>,
) -> Option<(EntryId, RemoteSteps)> {
    let entries = &model.entries;
    let tools = session.plugin_tools();
    let owner = |entry: &flux_agent::Entry| match &entry.kind {
        EntryKind::Tool(tool) => tools.of_step(&tool.name).map(|tool| tool.plugin.clone()),
        _ => None,
    };
    let items = crate::agents::transcript::items(entries, &owner);
    let span = |item: &Item| match item {
        Item::Group { start, end } => Some((*start, *end)),
        Item::Entry(index) if crate::agents::transcript::is_minor(&entries[*index].kind) => {
            Some((*index, *index + 1))
        }
        Item::Entry(_) => None,
    };
    let (start, end) = match at {
        None => span(items.last()?)?,
        Some(at) => items
            .iter()
            .filter_map(span)
            .find(|(start, _)| entries[*start].id == at)?,
    };
    let group: Vec<&flux_agent::Entry> = entries[start..end].iter().collect();
    let lines: Vec<String> = group
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Tool(tool) => Some(step_line(tool, &model.info.cwd, &model.tasks)),
            _ => None,
        })
        .collect();
    if lines.is_empty() {
        return None;
    }
    Some((
        entries[start].id,
        RemoteSteps {
            group: 0,
            summary: crate::agents::transcript::group_summary(&group),
            lines,
            done: false,
        },
    ))
}

/// A step as the chat's row says it: «Read src/config.rs».
fn step_line(tool: &ToolEntry, root: &Path, tasks: &[flux_agent::TaskItem]) -> String {
    let summary = crate::agents::transcript::tool_summary(tool, root, tasks);
    let mut line = summary.title.to_string();
    if !summary.detail.is_empty() {
        line.push(' ');
        line.push_str(&summary.detail);
    }
    if let Some(meta) = summary.meta {
        line.push_str(" — ");
        line.push_str(&meta);
    }
    line
}

/// The last `count` messages of the conversation, the user's and Claude's, as Markdown.
fn transcript_items(entries: &[flux_agent::Entry], count: usize) -> Vec<TranscriptItem> {
    let mut items: Vec<TranscriptItem> = entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::User(user) if !user.cancelled => Some(TranscriptItem {
                user: true,
                text: crate::agents::transcript::bubble_text(&user.text).to_string(),
            }),
            EntryKind::Text { text, .. } if !text.trim().is_empty() => Some(TranscriptItem {
                user: false,
                text: text.clone(),
            }),
            _ => None,
        })
        .collect();
    let skip = items.len().saturating_sub(count);
    items.drain(..skip);
    items
}

/// A picture a plugin sends: the formats the chat's field takes.
fn read_image(path: &Path) -> Result<ImageAttachment, String> {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let media_type = match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => return Err("Only PNG, JPEG, GIF and WebP pictures can be sent".into()),
    };
    let data = std::fs::read(path).map_err(|err| format!("{}: {err}", path.display()))?;
    if data.len() > MAX_IMAGE_BYTES {
        return Err("The picture is larger than 10 MB".into());
    }
    Ok(ImageAttachment {
        media_type: media_type.to_string(),
        data: data.into(),
    })
}

pub(crate) fn remote_limits(agent: &str, agent_name: &str, limits: &RateLimits) -> Limits {
    let window = |window: &Option<flux_agent::LimitWindow>| {
        window.map(|window| {
            (
                crate::agents::percent(window.utilization).min(100) as u8,
                seconds(window.resets_at),
            )
        })
    };
    Limits {
        agent: agent.to_string(),
        agent_name: agent_name.to_string(),
        five_hour: window(&limits.five_hour),
        seven_day: window(&limits.seven_day),
        rejected: limits.status == LimitStatus::Rejected,
        groups: limits
            .groups
            .iter()
            .map(|g| UsageGroup {
                name: g.name.clone(),
                five_hour: window(&g.five_hour),
                seven_day: window(&g.seven_day),
            })
            .collect(),
    }
}

fn region_state(cx: &App) -> RegionState {
    let name = crate::base::agent_registry::default_factory(cx)
        .descriptor()
        .name
        .clone();
    verdict_to_region(region_guard::verdict(cx), &name)
}

fn region_state_for(agent_id: &str, cx: &App) -> RegionState {
    let name = crate::base::agent_registry::descriptor(agent_id, cx)
        .map(|d| d.name)
        .unwrap_or_else(|| agent_id.to_string());
    verdict_to_region(region_guard::verdict_for(agent_id, cx), &name)
}

fn verdict_to_region(verdict: Verdict, agent_name: &str) -> RegionState {
    match verdict.refusal() {
        Some(refusal) => RegionState::Blocked {
            country: refusal.country.clone().unwrap_or_default(),
            message: refusal.message_for(agent_name),
        },
        None if matches!(verdict, Verdict::Checking) => RegionState::Checking,
        None => RegionState::Allowed,
    }
}

/// The projects open in windows, then the recent ones.
fn projects(cx: &App) -> Vec<RemoteProject> {
    let open: Vec<PathBuf> = cx
        .windows()
        .into_iter()
        .filter_map(|window| window.downcast::<Workspace>())
        .filter_map(|window| {
            window
                .read(cx)
                .ok()
                .and_then(|workspace| workspace.root().map(Path::to_path_buf))
        })
        .collect();
    let project = |path: &Path, open: bool| RemoteProject {
        path: path.to_string_lossy().into_owned(),
        name: path
            .file_name()
            .map_or_else(|| path.to_string_lossy(), |name| name.to_string_lossy())
            .into_owned(),
        open,
    };
    let canonical =
        |path: &Path| flux_platform::path_style::canonicalize(path).unwrap_or(path.to_path_buf());
    let mut list: Vec<RemoteProject> = open.iter().map(|path| project(path, true)).collect();
    let mut known: Vec<PathBuf> = open.iter().map(|path| canonical(path)).collect();
    for path in crate::project::recent::load() {
        let path = canonical(&path);
        if !known
            .iter()
            .any(|known| flux_platform::same_path(known, &path))
        {
            list.push(project(&path, false));
            known.push(path);
        }
    }
    list
}

// --- Scenarios ---

/// `FLUX_HUB_LOG=<file>`: every event the hub posts, a line each after the milliseconds since the
/// app started (scenarios check the flows and the pace).
#[cfg(feature = "scenario")]
fn log_event(plugin: Option<&str>, event: &RemoteEvent) {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let Some(path) = std::env::var_os("FLUX_HUB_LOG") else {
        return;
    };
    let ms = START.get_or_init(Instant::now).elapsed().as_millis();
    let summary = match event {
        RemoteEvent::Images { session, images } => {
            let items: Vec<String> = images
                .iter()
                .map(|img| {
                    format!(
                        "{}({}B, {:?})",
                        img.media_type,
                        img.data.len(),
                        img.filename.as_deref().unwrap_or("")
                    )
                })
                .collect();
            format!(
                "Images {{ session: {session:?}, count: {}, items: [{}] }}",
                images.len(),
                items.join(", ")
            )
        }
        other => format!("{other:?}"),
    };
    let line = match plugin {
        Some(plugin) => format!("{ms}\tTO {plugin} {summary}\n"),
        None => format!("{ms}\t{summary}\n"),
    };
    use std::io::Write;
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = file.write_all(line.as_bytes());
    }
}

/// A scenario's `hub:` step (`app/scenario.rs`): the call as a plugin would make it; the reply comes
/// back on the channel.
#[cfg(feature = "scenario")]
pub(crate) fn scenario_call(
    call: RemoteCall,
    cx: &mut App,
) -> std::sync::mpsc::Receiver<RemoteReply> {
    let (reply, replies) = std::sync::mpsc::channel();
    handle("scenario", call, reply, cx);
    replies
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_agent::session::{Question, QuestionOption};
    use serde_json::json;

    fn pending(tool: &str, kind: PendingKind, suggestions: Vec<serde_json::Value>) -> Pending {
        Pending {
            id: "r1".into(),
            tool_use_id: "t1".into(),
            tool: tool.into(),
            display_name: tool.into(),
            description: None,
            input: json!({ "command": "git push", "description": "Push" }),
            kind,
            suggestions,
            permission_options: Vec::new(),
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: false,
            from_agent: false,
        }
    }

    #[test]
    fn a_permission_reads_as_its_card() {
        let rule = json!({
            "type": "addRules",
            "behavior": "allow",
            "destination": "localSettings",
            "rules": [{ "toolName": "Bash", "ruleContent": "git push:*" }],
        });
        let request = remote_request(
            &pending("Bash", PendingKind::Tool, vec![rule.clone()]),
            Path::new("/p"),
            "Claude",
        );
        let RequestKind::Permission(permission) = request.kind else {
            panic!("a permission");
        };
        assert_eq!(permission.title, "Run a command?");
        assert_eq!(permission.subject.as_deref(), Some("git push"));
        assert_eq!(permission.choices.len(), 1);
        assert_eq!(permission.choices[0].0, "0");
        assert!(permission.choices[0].1.contains("git push:*"));
        // The choice goes back as the suggestion to remember.
        let answer = flux_answer(
            &pending("Bash", PendingKind::Tool, vec![rule.clone()]),
            RemoteAnswer::Allow {
                choice: Some("0".into()),
            },
        );
        assert_eq!(
            answer,
            Ok(Answer::Allow {
                remember: vec![rule]
            })
        );
    }

    #[test]
    fn answers_go_the_cards_way() {
        let tool = pending("Bash", PendingKind::Tool, Vec::new());
        assert!(
            flux_answer(
                &tool,
                RemoteAnswer::Allow {
                    choice: Some("3".into())
                }
            )
            .is_err()
        );
        // No words: Flux's own, and the turn stops — as the card's Deny.
        assert_eq!(
            flux_answer(
                &tool,
                RemoteAnswer::Deny {
                    message: String::new()
                }
            ),
            Ok(crate::agents::cards::deny(""))
        );
        let questions = PendingKind::Questions(vec![Question {
            question: "Which?".into(),
            header: "Pick".into(),
            options: vec![
                QuestionOption {
                    value: "A".into(),
                    label: "A".into(),
                    description: String::new(),
                    preview: None,
                },
                QuestionOption {
                    value: "B".into(),
                    label: "B".into(),
                    description: String::new(),
                    preview: None,
                },
            ],
            multi_select: true,
        }]);
        let asked = pending("AskUserQuestion", questions, Vec::new());
        assert_eq!(
            flux_answer(
                &asked,
                RemoteAnswer::Answers(vec![vec!["A".into(), "B".into()]])
            ),
            Ok(Answer::Answers(vec![("Which?".into(), "A, B".into())]))
        );
        let plan = pending(
            "ExitPlanMode",
            PendingKind::Plan {
                plan: "# Plan".into(),
                path: None,
            },
            Vec::new(),
        );
        assert_eq!(
            flux_answer(&plan, RemoteAnswer::ApprovePlan { accept_edits: true }),
            Ok(Answer::ApprovePlan { accept_edits: true })
        );
        assert!(flux_answer(&plan, RemoteAnswer::Allow { choice: None }).is_err());
        assert_eq!(
            remote_request(&plan, Path::new("/p"), "Claude").kind,
            RequestKind::Plan("# Plan".into())
        );
    }

    #[test]
    fn modes_both_ways() {
        for mode in [
            RemoteMode::Ask,
            RemoteMode::AcceptEdits,
            RemoteMode::Plan,
            RemoteMode::Bypass,
        ] {
            assert_eq!(remote_mode(mode_role(mode).unwrap()), mode);
        }
        assert_eq!(mode_role(RemoteMode::Other), None);
        assert_eq!(remote_mode(ModeRole::DontAsk), RemoteMode::Other);
    }

    #[test]
    fn long_diffs_are_cut() {
        let diff: String = (0..50).map(|line| format!("+{line}\n")).collect();
        let short = short_diff(&diff, 10);
        assert_eq!(short.lines().count(), 11);
        assert!(short.ends_with("… 40 more lines\n"));
        assert_eq!(short_diff("+a\n", 10), "+a\n");
    }

    #[test]
    fn limits_in_percent_and_groups() {
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_900_000_000);
        let limits = RateLimits {
            status: LimitStatus::Rejected,
            five_hour: Some(flux_agent::LimitWindow {
                utilization: 0.494,
                resets_at: at,
            }),
            seven_day: None,
            groups: vec![flux_agent::LimitGroup {
                name: "Gemini Models".into(),
                description: None,
                five_hour: Some(flux_agent::LimitWindow {
                    utilization: 0.625,
                    resets_at: at,
                }),
                seven_day: None,
            }],
        };
        assert_eq!(
            remote_limits("gemini", "Gemini", &limits),
            Limits {
                agent: "gemini".into(),
                agent_name: "Gemini".into(),
                five_hour: Some((49, 1_900_000_000)),
                seven_day: None,
                rejected: true,
                groups: vec![flux_plugin::claude_remote::UsageGroup {
                    name: "Gemini Models".into(),
                    five_hour: Some((63, 1_900_000_000)),
                    seven_day: None,
                }],
            }
        );
    }

    #[test]
    fn acp_permission_options_round_trip() {
        let mut p = pending("Bash", PendingKind::Tool, Vec::new());
        p.permission_options = vec![
            flux_agent::PermissionOption {
                option_id: "allow-once".into(),
                name: "Allow once".into(),
                kind: flux_agent::PermissionOptionKind::AllowOnce,
            },
            flux_agent::PermissionOption {
                option_id: "allow-always".into(),
                name: "Always allow".into(),
                kind: flux_agent::PermissionOptionKind::AllowAlways,
            },
        ];
        let req = remote_request(&p, Path::new("/p"), "Gemini");
        let RequestKind::Permission(perm) = req.kind else {
            panic!("expected permission");
        };
        assert!(perm.choices.iter().any(|(k, _)| k == "opt:allow-always"));
        assert_eq!(
            flux_answer(
                &p,
                RemoteAnswer::Allow {
                    choice: Some("opt:allow-always".into())
                }
            ),
            Ok(Answer::ChooseOption {
                option_id: "allow-always".into()
            })
        );
    }

    #[test]
    fn collect_generated_images_only_forwards_completed_non_private_generations() {
        use flux_agent::session::{Entry, ToolResult, UserEntry};
        let mut model = Session::new(AgentId::from("chatgpt"), PathBuf::from("/project"));
        // 1. User-supplied image must NEVER be forwarded.
        model.entries.push(Entry {
            id: 1,
            kind: EntryKind::User(UserEntry {
                text: "look".into(),
                images: vec![ImageAttachment {
                    media_type: "image/png".into(),
                    data: vec![1, 2, 3].into(),
                }],
                at: None,
                uuid: None,
                queued: false,
                cancelled: false,
            }),
        });
        // 2. Non-generation MCP tool image (e.g. fluxgram_view_media) must NOT be forwarded.
        model.entries.push(Entry {
            id: 2,
            kind: EntryKind::Tool(Box::new(ToolEntry {
                started: Instant::now(),
                tool_use_id: "mcp-1".into(),
                name: "mcp__flux__fluxgram_view_media".into(),
                call: ToolCall::Mcp {
                    server: "flux".into(),
                    tool: "fluxgram_view_media".into(),
                },
                input: json!({}),
                state: ToolState::Done,
                result: Some(ToolResult {
                    text: String::new(),
                    structured: None,
                    is_error: false,
                    images: vec![ImageAttachment {
                        media_type: "image/jpeg".into(),
                        data: vec![4, 5, 6].into(),
                    }],
                    diffs: Vec::new(),
                }),
                children: Vec::new(),
                task: None,
            })),
        });
        // 3. Running or failed ImageGeneration must NOT be forwarded.
        model.entries.push(Entry {
            id: 3,
            kind: EntryKind::Tool(Box::new(ToolEntry {
                started: Instant::now(),
                tool_use_id: "gen-running".into(),
                name: "image_generation".into(),
                call: ToolCall::ImageGeneration {
                    prompt: "wip".into(),
                    revised_prompt: None,
                    saved_path: None,
                },
                input: json!({}),
                state: ToolState::Running,
                result: Some(ToolResult {
                    text: String::new(),
                    structured: None,
                    is_error: false,
                    images: vec![ImageAttachment {
                        media_type: "image/png".into(),
                        data: vec![7, 8].into(),
                    }],
                    diffs: Vec::new(),
                }),
                children: Vec::new(),
                task: None,
            })),
        });
        // 4. Completed ImageGeneration IS forwarded with caption and filename.
        model.entries.push(Entry {
            id: 4,
            kind: EntryKind::Tool(Box::new(ToolEntry {
                started: Instant::now(),
                tool_use_id: "gen-ok".into(),
                name: "image_generation".into(),
                call: ToolCall::ImageGeneration {
                    prompt: "A glowing moon".into(),
                    revised_prompt: Some("Detailed moon".into()),
                    saved_path: Some(PathBuf::from("/tmp/moon.png")),
                },
                input: json!({}),
                state: ToolState::Done,
                result: Some(ToolResult {
                    text: String::new(),
                    structured: None,
                    is_error: false,
                    images: vec![ImageAttachment {
                        media_type: "image/png".into(),
                        data: vec![0x89, b'P', b'N', b'G'].into(),
                    }],
                    diffs: Vec::new(),
                }),
                children: Vec::new(),
                task: None,
            })),
        });

        let mut posted = HashSet::new();
        // Private sessions forward nothing.
        assert!(collect_generated_images(&model, &posted, false).is_empty());

        // Allowed sessions forward only entry #4.
        let batches = collect_generated_images(&model, &posted, true);
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].0, 4);
        assert_eq!(batches[0].1.len(), 1);
        assert_eq!(batches[0].1[0].media_type, "image/png");
        assert_eq!(batches[0].1[0].filename.as_deref(), Some("moon.png"));
        assert_eq!(batches[0].1[0].caption.as_deref(), Some("A glowing moon"));

        // Already-posted entries are not emitted again.
        posted.extend(completed_generations(&model).map(|(id, _)| id));
        assert_eq!(posted, HashSet::from([4]));
        assert!(collect_generated_images(&model, &posted, true).is_empty());
    }
}
