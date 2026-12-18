//! Claude Code in the window (stage 9, wiki ADR-030): the hub of the window's Claude sessions.
//! It finds `claude` and checks the sign-in, starts and closes sessions, reports the subscription's
//! limits (one value for all windows, [`LatestLimits`]), and tells the window what needs it: a
//! question for the user, an edit to show in a diff tab, files Claude changed, a session that
//! finished or failed.
//!
//! A session's chat lives in an editor tab ([`crate::agents::chat`]); the console in the left island
//! ([`crate::agents::console`]) lists the sessions (part «Пульт Claude»). Closing a chat's tab doesn't
//! end its session: one that works or waits for the user goes on, an idle one is unloaded — its
//! process stops, the console keeps it, opening it resumes it. Keys, as the Claude Code plugin for
//! JetBrains IDEs: ⌘Esc focuses the console or goes back to the last chat, ⌥⌘K puts the selection
//! into the message.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use flux_agent::{
    AgentFactory, AgentId, AgentSettings, AgentStatus, EffortOption, EntryKind, ModeOption,
    ModeRole, ModelOption, Notice, PendingKind, RateLimits, SavedSession, SessionCatalog,
    SessionStartOptions, SlashCommand, Status, TerminalCommand, find_mode_by_role,
};
use gpui::{
    Action, App, AppContext, Context, Entity, EntityId, EventEmitter, Global, KeyBinding,
    Subscription, Task, WeakEntity, actions,
};

use crate::agents::console::SessionRef;
use crate::agents::history::{self, ConsoleState, OpenSessions, SessionPlace};
use crate::agents::session::{ClaudeSession, SessionEvent};
use crate::base::{agent_registry, region_guard, settings};
use crate::i18n::{tr, trf};
use crate::plugins::PluginStore;

actions!(
    claude,
    [
        /// ⌘Esc: shows the console and focuses it; from the console, back to the last chat (else the
        /// editor).
        ToggleClaude,
        /// ⌥⌘K: the editor's file and selected lines go into the message as a mention.
        AddSelectionToClaude,
        /// A new session in a new editor tab.
        NewSession,
        /// Stops the running turn of the current session (Esc in the message field).
        Interrupt,
        /// The current session goes on in the terminal CLI (`claude --resume`): for what only the
        /// terminal does (`/config`, `/mcp`).
        OpenInTerminal,
        /// Renames the current session.
        RenameSession,
        /// Closes the current session's tab (the session stays in the console).
        CloseSession,
        /// Signs in to Claude: `claude auth login` in a terminal.
        SignIn,
        /// Looks for `claude` and the sign-in again (after installing or signing in).
        CheckAgain,
        /// Settings → Claude Code.
        OpenSettings,
        /// "Resume Session…" (the history button, `/resume`, the palette): the project's saved
        /// sessions in a popup; the chosen one comes back in a tab (part 9.2).
        ResumeSession,
    ]
);

/// Shows a session's chat: the "Show" of its notification.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude, no_json)]
pub struct ShowSession(pub EntityId);

/// Types a command into a new terminal without running it (installing Claude Code).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude, no_json)]
pub struct TypeInTerminal(pub String);

/// Why a session's process stopped: its last output in a dialog (an error card's "Details").
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude, no_json)]
pub struct ShowExitDetails {
    pub title: String,
    pub output: String,
}

/// The official installer and Homebrew, as the Claude Code documentation gives them.
#[cfg(not(windows))]
pub const INSTALL_COMMANDS: [(&str, &str); 2] = [
    (
        "Native installer",
        "curl -fsSL https://claude.ai/install.sh | bash",
    ),
    ("Homebrew", "brew install --cask claude-code"),
];

/// Windows: the official installer (a PowerShell command: the terminal's shell there) and npm, as
/// the Claude Code documentation gives them.
#[cfg(windows)]
pub const INSTALL_COMMANDS: [(&str, &str); 2] = [
    (
        "Native installer",
        "irm https://claude.ai/install.ps1 | iex",
    ),
    ("npm", "npm install -g @anthropic-ai/claude-code"),
];

/// How often the sessions' badges redraw while one works (their clocks, part 10.2).
const BADGE_TICK: Duration = Duration::from_secs(1);

/// How often and how long the sign-in is checked after "Sign In" opened `claude auth login`.
const SIGN_IN_POLL: Duration = Duration::from_secs(2);
const SIGN_IN_WAIT: Duration = Duration::from_secs(300);

pub fn init(cx: &mut App) {
    crate::agents::system_notify::init(cx);
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-shift-1", ToggleClaude, Some("Workspace")),
            // macOS sends cmd-shift-1 as cmd-!: shift is already accounted for in the character.
            KeyBinding::new("cmd-!", ToggleClaude, Some("Workspace")),
            KeyBinding::new("cmd-escape", ToggleClaude, Some("Workspace")),
            KeyBinding::new("alt-cmd-k", AddSelectionToClaude, Some("Editor")),
        ],
    );
}

/// Opens a new draft session for a specific registered agent ID (`"claude"`, `"gemini"`, …).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude, no_json)]
pub struct NewSessionWithAgent(pub String);

/// Whether at least one coding agent is on (Settings → Agents): off hides the launchpad icon and
/// keys.
pub fn enabled(cx: &App) -> bool {
    crate::base::agent_registry::has_enabled_agent(cx)
}

/// Where the default agent's CLI stands for this window (mapped from [`AgentStatus`]).
#[derive(Debug, Clone, PartialEq)]
pub enum CliState {
    /// Looking for it, asking its version and the sign-in.
    Checking,
    /// Not installed (nowhere on the search path).
    Missing,
    /// Installed, signed out.
    SignedOut {
        executable: PathBuf,
        version: Option<String>,
    },
    Ready {
        executable: PathBuf,
        version: String,
        /// The account's email.
        account: Option<String>,
    },
    /// It is there but doesn't answer as expected.
    Failed(String),
    /// Windows: installed, but a runtime dependency (e.g. Git Bash) is missing.
    NoGitBash,
}

impl CliState {
    /// The executable path, when one was found.
    pub fn executable(&self) -> Option<&Path> {
        match self {
            CliState::SignedOut { executable, .. } | CliState::Ready { executable, .. } => {
                Some(executable.as_path())
            }
            _ => None,
        }
    }

    pub fn from_status(status: AgentStatus) -> Self {
        match status {
            AgentStatus::Missing => CliState::Missing,
            AgentStatus::SignedOut {
                executable,
                version,
                ..
            } => CliState::SignedOut {
                executable,
                version,
            },
            AgentStatus::Ready {
                executable,
                version,
                account,
                ..
            } => CliState::Ready {
                executable,
                version,
                account,
            },
            AgentStatus::NeedsDependency { .. } => CliState::NoGitBash,
            AgentStatus::Failed(err) => CliState::Failed(err),
        }
    }
}

/// The overall state of the window's sessions: the launchpad's dot, the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    None,
    Idle,
    Working,
    /// A session waits for the user.
    Waiting,
}

/// What the hub tells the window.
#[derive(Debug, Clone, PartialEq)]
pub enum ClaudeStoreEvent {
    SessionAdded(Entity<ClaudeSession>),
    SessionRemoved(Entity<ClaudeSession>),
    /// A session asks the user something (the CLI's request id).
    Attention {
        session: Entity<ClaudeSession>,
        request: String,
    },
    /// The question went (answered, withdrawn).
    Resolved {
        session: Entity<ClaudeSession>,
        request: String,
    },
    /// A session finished its work: nothing runs in it any more after a turn.
    Finished {
        session: Entity<ClaudeSession>,
        is_error: bool,
    },
    /// A session's process stopped by itself with an error.
    Failed {
        session: Entity<ClaudeSession>,
        code: Option<i32>,
        stderr: Vec<String>,
    },
    /// Claude changed these files.
    FilesChanged(Vec<PathBuf>),
    /// The CLI's state, the limits, a session's status or title: redraw.
    Changed,
    /// Claude calls a Flux tool: the window runs it ([`crate::agents::tools::call`]) and answers
    /// the session ([`ClaudeSession::answer_tool`]).
    ToolCall {
        session: Entity<ClaudeSession>,
        request: String,
        tool: String,
        input: serde_json::Value,
    },
    /// An edit of Claude ran: the window tells Claude what language servers now find wrong in the
    /// file ([`crate::agents::tools::after_edit`], [`ClaudeSession::answer_edit_hook`]).
    EditHook {
        session: Entity<ClaudeSession>,
        request: String,
        path: PathBuf,
    },
    /// A session open when the project last closed came back (Settings → Claude Code → "Reopen
    /// sessions with the project"): its chat goes back to an editor tab (`active` — the active one)
    /// without coming into sight.
    SessionRestored {
        session: Entity<ClaudeSession>,
        place: SessionPlace,
        active: bool,
    },
}

/// A session of the console's "Now".
#[derive(Debug, Clone, PartialEq)]
pub enum ConsoleItem {
    /// In this window: working, waiting, idle, its process maybe not started yet.
    Live(Entity<ClaudeSession>),
    /// Unloaded: no process, no chat; opening it resumes it.
    Unloaded(SavedSession),
}

/// Runtime probe state cached per registered agent in [`ClaudeStore`].
#[derive(Debug, Clone)]
pub struct AgentRuntimeState {
    pub cli: CliState,
    pub tier: Option<String>,
    pub models: Vec<ModelOption>,
    pub modes: Vec<ModeOption>,
    pub efforts: Vec<EffortOption>,
    /// The slash commands and skills the agent's last session or catalog listed: a draft's `/`
    /// menu before its process starts (no probe lists them).
    pub commands: Vec<SlashCommand>,
    /// The agent's own default model reported by its last fresh session (e.g. Gemini's
    /// `currentModelId` from `session/new`), so drafts show the active model and its effort chip
    /// even when Settings → Agents leaves the model on default.
    pub default_model: Option<String>,
}

impl Default for AgentRuntimeState {
    fn default() -> Self {
        Self {
            cli: CliState::Checking,
            tier: None,
            models: Vec::new(),
            modes: Vec::new(),
            efforts: Vec::new(),
            commands: Vec::new(),
            default_model: None,
        }
    }
}

pub struct ClaudeStore {
    factory: Arc<dyn AgentFactory>,
    root: Option<PathBuf>,
    cli: CliState,
    /// Per-agent runtime probe state (CLI readiness, account, tier, models, modes, efforts).
    agent_states: HashMap<String, AgentRuntimeState>,
    /// Models discovered during [`AgentFactory::probe`] for the default agent.
    probed_models: Vec<ModelOption>,
    _limits_fetches: HashMap<String, Task<()>>,
    sessions: Vec<Entity<ClaudeSession>>,
    /// The subscription's limits changed (a session of any window reported them, the CLI was
    /// asked): the window shows them.
    _limits: Subscription,
    /// Region check updates: once an agent becomes allowed, fetch its limits right away.
    _region: Option<Subscription>,
    /// Agent IDs whose standalone `fetch_limits` request is currently in flight.
    limits_in_flight: HashSet<String>,
    /// Sessions that worked since they were last idle: their idle is the end of the work.
    busy: HashSet<EntityId>,
    _agent_checks: HashMap<String, Task<()>>,
    /// The agents' catalogs being listed for this window's drafts ([`Self::offer_catalog`]).
    _catalogs: HashMap<String, Task<()>>,
    /// Polls the sign-in while login runs in a terminal.
    _sign_in: Option<Task<()>>,
    subscriptions: Vec<(Entity<ClaudeSession>, Subscription)>,
    /// The sessions the root had open when it last closed that haven't come back yet: each agent
    /// brings back its own once it is ready, and until then (turned off, not ready, its listing
    /// failed) they stay in what is saved for the root. `None` until read for the root.
    pending_open: Option<OpenSessions>,
    /// The agents whose transcripts are being listed to bring their sessions back.
    _restores: HashMap<String, Task<()>>,
    /// What was last saved for the root: an unchanged state isn't written again.
    saved_open: Option<OpenSessions>,
    /// When each session last finished its work: "Done · 2 min ago" in its status tooltip.
    finished: HashMap<EntityId, Instant>,
    /// Redraws the window each second while a session works: the clocks on the sessions' badges.
    _ticker: Option<Task<()>>,
    // --- The console (part «Пульт Claude» / «Агенты») ---
    /// "Now" by CLI id: the sessions of the console that may be unloaded (live ones are found by
    /// their entities). The latest first.
    console_ids: Vec<String>,
    /// The archive: out of "Now", still in the history.
    archived: Vec<String>,
    /// Remembered agent ID for persisted console sessions.
    console_agents: BTreeMap<String, String>,
    /// Sessions that finished their work out of sight: "Done" until their chat is shown.
    unseen: HashSet<EntityId>,
    /// When each live session last finished a turn in this window.
    worked: HashMap<EntityId, SystemTime>,
    /// Sessions just unloaded, until the saved list has them.
    placeholders: HashMap<String, SavedSession>,
    /// The root's saved sessions (`None` until first read).
    saved: Option<Vec<SavedSession>>,
    _saved: Option<Task<()>>,
    /// The console as last written for the root: `None` until it was read.
    saved_console: Option<ConsoleState>,
    /// The window's plugins: the tools of those running join each new session's MCP server
    /// (API 0.5, [`crate::plugins::tools`]).
    plugins: Option<WeakEntity<PluginStore>>,
}

impl EventEmitter<ClaudeStoreEvent> for ClaudeStore {}

impl ClaudeStore {
    pub fn new(root: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let factory = crate::base::agent_registry::default_factory(cx);
        let region = crate::base::region_guard::global(cx).map(|guard| {
            cx.observe(&guard, |this, _, cx| {
                this.fetch_limits_for_ready_agents(cx);
            })
        });
        let mut store = Self {
            factory,
            root,
            cli: CliState::Checking,
            agent_states: HashMap::new(),
            probed_models: Vec::new(),
            _limits_fetches: HashMap::new(),
            sessions: Vec::new(),
            _limits: cx.observe_global::<LatestLimits>(|_, cx| {
                cx.emit(ClaudeStoreEvent::Changed);
                cx.notify();
            }),
            _region: region,
            limits_in_flight: HashSet::new(),
            busy: HashSet::new(),
            _agent_checks: HashMap::new(),
            _catalogs: HashMap::new(),
            _sign_in: None,
            subscriptions: Vec::new(),
            pending_open: None,
            _restores: HashMap::new(),
            saved_open: None,
            finished: HashMap::new(),
            _ticker: None,
            console_ids: Vec::new(),
            archived: Vec::new(),
            console_agents: BTreeMap::new(),
            unseen: HashSet::new(),
            worked: HashMap::new(),
            placeholders: HashMap::new(),
            saved: None,
            _saved: None,
            saved_console: None,
            plugins: None,
        };
        store.load_console();
        store.hydrate_from_cache(cx);
        store.refresh_saved(cx);
        store.check_quiet(cx);
        store.fetch_limits_for_ready_agents(cx);
        store
    }

    pub fn factory(&self) -> &Arc<dyn AgentFactory> {
        &self.factory
    }

    pub fn cli(&self) -> &CliState {
        &self.cli
    }

    /// Runtime probe state for a specific agent ID.
    pub fn agent_state(&self, agent_id: &str) -> Option<&AgentRuntimeState> {
        self.agent_states.get(agent_id)
    }

    /// True if `agent_id` probed as ready.
    pub fn is_agent_ready(&self, agent_id: &str) -> bool {
        self.agent_states
            .get(agent_id)
            .is_some_and(|s| matches!(s.cli, CliState::Ready { .. }))
    }

    /// True if `agent_id` is currently probing its CLI.
    pub fn is_agent_checking(&self, agent_id: &str) -> bool {
        self.agent_states
            .get(agent_id)
            .is_none_or(|s| matches!(s.cli, CliState::Checking))
    }

    /// True if any enabled agent is still probing its CLI.
    pub fn any_enabled_agent_checking(&self, cx: &App) -> bool {
        crate::base::agent_registry::enabled_factories(cx)
            .into_iter()
            .any(|f| self.is_agent_checking(f.descriptor().id.as_str()))
    }

    /// True if any agent enabled in Settings → Agents probed as ready (a turned-off one starts
    /// nothing, even when its CLI is ready).
    pub fn any_agent_ready(&self, cx: &App) -> bool {
        crate::base::agent_registry::enabled_factories(cx)
            .iter()
            .any(|f| self.is_agent_ready(f.descriptor().id.as_str()))
    }

    /// Refreshes the cached default factory (e.g. after Settings → Agents changes the default).
    pub fn refresh_default_factory(&mut self, cx: &mut Context<Self>) {
        self.factory = crate::base::agent_registry::default_factory(cx);
        let id = self.factory.descriptor().id.as_str().to_string();
        if let Some(state) = self.agent_states.get(&id).cloned() {
            self.cli = state.cli;
            self.probed_models = state.models;
        }
        cx.emit(ClaudeStoreEvent::Changed);
        cx.notify();
    }

    /// The window's plugins, whose tools the sessions offer Claude (set once the window made
    /// them).
    pub(crate) fn set_plugins(&mut self, plugins: WeakEntity<PluginStore>) {
        self.plugins = Some(plugins);
    }

    /// The window's plugins (the hub of remote work names the window by their store's id).
    pub(crate) fn plugins(&self) -> Option<&WeakEntity<PluginStore>> {
        self.plugins.as_ref()
    }

    /// True if the window can start sessions: an enabled agent is ready.
    pub fn is_ready(&self, cx: &App) -> bool {
        self.any_agent_ready(cx)
    }

    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    /// The project root changed: new sessions work there (running ones keep theirs); the sessions
    /// the new project had open come back.
    pub fn set_root(&mut self, root: Option<PathBuf>, cx: &mut Context<Self>) {
        if self.root != root {
            self.root = root;
            self.pending_open = None;
            self._restores.clear();
            self.saved_open = None;
            self.load_console();
            self.saved = None;
            self.refresh_saved(cx);
            self.restore(cx);
        }
        cx.notify();
    }

    pub fn sessions(&self) -> &[Entity<ClaudeSession>] {
        &self.sessions
    }

    // --- The console (part «Пульт Claude») ---

    /// The console's "Now": the live sessions and the unloaded ones (closed while idle, or back
    /// after a restart) that aren't archived, the latest activity first.
    pub fn console(&self, cx: &App) -> Vec<ConsoleItem> {
        // A session takes the top when it comes into "Now" and stays where it is: opening it, a
        // turn starting don't move it. Live sessions not in the kept order yet (new ones, resumed
        // from the history) are on top, the latest first; then the kept order.
        let id_of =
            |session: &Entity<ClaudeSession>| session.read(cx).session_id().map(str::to_string);
        let mut items: Vec<ConsoleItem> = self
            .sessions
            .iter()
            .rev()
            .filter(|session| id_of(session).is_none_or(|id| !self.console_ids.contains(&id)))
            .cloned()
            .map(ConsoleItem::Live)
            .collect();
        for id in &self.console_ids {
            if self.archived.contains(id) {
                continue;
            }
            if let Some(session) = self.open_session(id, cx) {
                items.push(ConsoleItem::Live(session));
                continue;
            }
            let saved = self.placeholders.get(id).or_else(|| {
                self.saved
                    .as_deref()
                    .and_then(|saved| saved.iter().find(|saved| &saved.id == id))
            });
            if let Some(saved) = saved {
                items.push(ConsoleItem::Unloaded(saved.clone()));
            }
        }
        items
    }

    /// Whether the session finished its work out of sight and its chat wasn't shown since.
    pub fn is_unseen(&self, id: EntityId) -> bool {
        self.unseen.contains(&id)
    }

    /// The session's chat was shown: its "Done" is seen.
    pub fn mark_seen(&mut self, id: EntityId, cx: &mut Context<Self>) {
        if self.unseen.remove(&id) {
            cx.emit(ClaudeStoreEvent::Changed);
            cx.notify();
        }
    }

    /// Fixes the order of "Now" as shown: the live sessions on top that aren't kept yet take their
    /// places in it, so nothing moves later (their tab opening, a turn starting). Only once the
    /// saved sessions are read: before that the unloaded ones aren't shown and would sink.
    fn keep_order(&mut self, cx: &App) {
        if self.saved.is_none() {
            return;
        }
        let mut order: Vec<String> = Vec::new();
        for item in self.console(cx) {
            let id = match &item {
                ConsoleItem::Live(session) => session.read(cx).session_id().map(str::to_string),
                ConsoleItem::Unloaded(saved) => Some(saved.id.clone()),
            };
            if let Some(id) = id
                && !order.contains(&id)
            {
                order.push(id);
            }
        }
        for id in &self.console_ids {
            if !order.contains(id) {
                order.push(id.clone());
            }
        }
        self.console_ids = order;
    }

    /// When the session last worked: its last turn's end in this window, else when its transcript
    /// was last written.
    pub fn last_worked(&self, session: &Entity<ClaudeSession>, cx: &App) -> Option<SystemTime> {
        if let Some(at) = self.worked.get(&session.entity_id()) {
            return Some(*at);
        }
        let id = session.read(cx).session_id()?;
        self.placeholders
            .get(id)
            .or_else(|| {
                self.saved
                    .as_deref()
                    .and_then(|saved| saved.iter().find(|saved| saved.id == id))
            })
            .map(|saved| saved.modified)
    }

    /// Every saved session of the root (`~/.claude/projects/<root>`), the latest first, archived
    /// ones included; `None` until first read. Kept by the store and re-read in the background
    /// when sessions change ([`Self::refresh_saved`]).
    pub fn saved_sessions(&self) -> Option<&[SavedSession]> {
        self.saved.as_deref()
    }

    /// Reads the saved sessions again (the console opened, a session finished or was unloaded).
    pub fn refresh_saved(&mut self, cx: &mut Context<Self>) {
        if self.root.is_none() {
            self.saved = Some(Vec::new());
            self._saved = None;
            return;
        }
        let list = self.history(cx);
        self._saved = Some(cx.spawn(async move |this, cx| {
            let list = list.await;
            this.update(cx, |this, cx| {
                this.placeholders
                    .retain(|id, _| !list.iter().any(|saved| &saved.id == id));
                this.saved = Some(list);
                this._saved = None;
                cx.emit(ClaudeStoreEvent::Changed);
                cx.notify();
            })
            .ok();
        }));
    }

    /// Whether the session (by its CLI id) is in the archive.
    pub fn is_archived(&self, id: &str) -> bool {
        self.archived.iter().any(|known| known == id)
    }

    /// Moves an unloaded or saved session to the archive (a live one is unloaded by the window
    /// first). Kept in `claude-console.json`.
    pub fn archive(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.is_archived(id) {
            self.archived.insert(0, id.to_string());
        }
        self.console_ids.retain(|known| known != id);
        self.placeholders.remove(id);
        self.persist_console(cx);
        cx.emit(ClaudeStoreEvent::Changed);
        cx.notify();
    }

    /// Brings a session back from the archive into "Now".
    pub fn unarchive(&mut self, id: &str, cx: &mut Context<Self>) {
        self.archived.retain(|known| known != id);
        if !self.console_ids.iter().any(|known| known == id) {
            self.console_ids.insert(0, id.to_string());
        }
        self.persist_console(cx);
        cx.emit(ClaudeStoreEvent::Changed);
        cx.notify();
    }

    /// A session's tab closed while it is idle: its process stops and it stays in "Now" unloaded
    /// (opening it resumes it). One without an id yet (nothing was said) just ends.
    pub fn unload(&mut self, session: &Entity<ClaudeSession>, cx: &mut Context<Self>) {
        let (id, title, agent_id) = {
            let session = session.read(cx);
            (
                session.session_id().map(str::to_string),
                session.title().to_string(),
                session.agent_id().clone(),
            )
        };
        // It keeps its place in "Now": closing the session takes it out of the order first.
        self.keep_order(cx);
        let place = id
            .as_ref()
            .and_then(|id| self.console_ids.iter().position(|known| known == id));
        self.close_session(session, cx);
        let Some(id) = id else {
            return;
        };
        self.placeholders.insert(
            id.clone(),
            SavedSession {
                agent_id,
                id: id.clone(),
                title,
                prompt: None,
                branch: None,
                modified: SystemTime::now(),
                size: None,
                path: None,
            },
        );
        self.archived.retain(|known| known != &id);
        self.console_ids.retain(|known| known != &id);
        let place = place.unwrap_or(0).min(self.console_ids.len());
        self.console_ids.insert(place, id);
        self.refresh_saved(cx);
        self.persist_console(cx);
        cx.emit(ClaudeStoreEvent::Changed);
        cx.notify();
    }

    /// The console's Close: the session leaves "Now" — a live one ends, its process stops — and
    /// shows in the history ("Recent", "This Week") by its time. Not archived.
    pub fn close_from_console(&mut self, target: &SessionRef, cx: &mut Context<Self>) {
        match target {
            SessionRef::Live(session) => {
                if let Some(id) = session.read(cx).session_id().map(str::to_string) {
                    self.placeholders.remove(&id);
                }
                self.close_session(session, cx);
            }
            SessionRef::Saved(saved) => {
                self.console_ids.retain(|known| known != &saved.id);
                self.placeholders.remove(&saved.id);
            }
        }
        self.refresh_saved(cx);
        self.persist_console(cx);
        cx.emit(ClaudeStoreEvent::Changed);
        cx.notify();
    }

    /// Whether closing the session's tab keeps it running: Claude works, waits for the user, or a
    /// background task of the session still runs.
    pub fn keeps_running(session: &ClaudeSession) -> bool {
        let model = session.model();
        model.is_working() || crate::agents::status::glance(model).background > 0
    }

    /// The root's console as it was: "Now" (unloaded until opened) and the archive.
    fn load_console(&mut self) {
        self.console_ids.clear();
        self.archived.clear();
        self.console_agents.clear();
        self.placeholders.clear();
        self.saved_console = None;
        let Some(root) = &self.root else {
            return;
        };
        let state = history::load_console(root);
        self.console_ids = state.now.clone();
        self.archived = state.archived.clone();
        self.console_agents = state.agents.clone();
        self.saved_console = Some(state);
    }

    /// Writes the root's console when it changed: "Now" (the sessions of this root that have an id)
    /// and the archive.
    fn persist_console(&mut self, cx: &App) {
        let Some(root) = self.root.clone() else {
            return;
        };
        if self.saved_console.is_none() {
            return;
        }
        let mut now: Vec<String> = Vec::new();
        let mut agents = self.console_agents.clone();
        for item in self.console(cx) {
            let entry = match &item {
                ConsoleItem::Live(session) => {
                    let session = session.read(cx);
                    if session.model().info.cwd != root {
                        continue;
                    }
                    session
                        .session_id()
                        .map(|id| (id.to_string(), session.agent_id().as_str().to_string()))
                }
                ConsoleItem::Unloaded(saved) => {
                    Some((saved.id.clone(), saved.agent_id.as_str().to_string()))
                }
            };
            if let Some((id, agent_id)) = entry {
                agents.insert(id.clone(), agent_id);
                if !now.contains(&id) {
                    now.push(id);
                }
            }
        }
        // Unloaded ones whose transcript isn't listed yet stay.
        for id in &self.console_ids {
            if !now.contains(id) && !self.archived.contains(id) {
                now.push(id.clone());
            }
        }
        agents.retain(|id, _| now.contains(id) || self.archived.contains(id));
        self.console_agents = agents.clone();
        let state = ConsoleState {
            now,
            archived: self.archived.clone(),
            agents,
        };
        if self.saved_console.as_ref() == Some(&state) {
            return;
        }
        history::save_console(&root, &state);
        self.saved_console = Some(state);
    }

    /// A session by its entity id (a notification's "Show").
    pub fn session(&self, id: EntityId) -> Option<&Entity<ClaudeSession>> {
        self.sessions
            .iter()
            .find(|session| session.entity_id() == id)
    }

    /// The sessions that work or wait for the user: closing the window asks about them.
    pub fn working_sessions(&self, cx: &App) -> Vec<Entity<ClaudeSession>> {
        self.sessions
            .iter()
            .filter(|session| session.read(cx).model().is_working())
            .cloned()
            .collect()
    }

    /// When the session last finished its work (since it was opened in this window).
    pub fn finished_at(&self, id: EntityId) -> Option<Instant> {
        self.finished.get(&id).copied()
    }

    /// While a session works, the window redraws each second: the clocks on its pill, its editor
    /// tab and in their tooltips go on (part 10.2).
    fn update_ticker(&mut self, cx: &mut Context<Self>) {
        let live = |store: &Self, cx: &App| {
            store
                .sessions
                .iter()
                .any(|session| crate::agents::status::glance(session.read(cx).model()).is_live())
        };
        if !live(self, cx) {
            self._ticker = None;
            return;
        }
        if self._ticker.is_some() {
            return;
        }
        self._ticker = Some(cx.spawn(async move |store, cx| {
            loop {
                cx.background_executor().timer(BADGE_TICK).await;
                let going = store.update(cx, |store, cx| {
                    cx.emit(ClaudeStoreEvent::Changed);
                    live(store, cx)
                });
                if !matches!(going, Ok(true)) {
                    break;
                }
            }
            store.update(cx, |store, _| store._ticker = None).ok();
        }));
    }

    /// The overall activity of the sessions.
    pub fn activity(&self, cx: &App) -> Activity {
        let mut activity = if self.sessions.is_empty() {
            Activity::None
        } else {
            Activity::Idle
        };
        for session in &self.sessions {
            match session.read(cx).model().status {
                Status::WaitingForUser => return Activity::Waiting,
                Status::Working { .. } | Status::Starting => activity = Activity::Working,
                _ => {}
            }
        }
        activity
    }

    /// Hydrates `agent_states`, default models, and stale cached limits from `agent-probe-cache.json`
    /// so startup shows ready agents, models, and last known limits immediately on frame 0 while a
    /// background refresh validates everything.
    fn hydrate_from_cache(&mut self, cx: &mut Context<Self>) {
        let cache = load_probe_cache();
        let default_id = self.factory.descriptor().id.as_str().to_string();
        for factory in crate::base::agent_registry::all_factories(cx) {
            let id = factory.descriptor().id.as_str().to_string();
            let configured_path = settings::agent_config(&id, cx).path;
            let Some(entry) = cache.agents.get(&id) else {
                continue;
            };
            if entry.configured_path != configured_path || !entry.executable.exists() {
                continue;
            }
            let runtime = entry.to_runtime_state();
            note_ready(&id, true, cx);
            if id == default_id {
                if !runtime.models.is_empty() {
                    self.probed_models = runtime.models.clone();
                }
                self.cli = runtime.cli.clone();
            }
            self.agent_states.insert(id.clone(), runtime);
            if let Some(limits) = &entry.limits
                && latest_limits_for(&id, cx).is_none()
            {
                seed_cached_limits(AgentId::from(id.as_str()), limits.clone(), cx);
            }
        }
    }

    /// Background probe on startup: keeps cached Ready states visible without flickering to
    /// `Checking…`, while uncached agents show `Checking…`.
    fn check_quiet(&mut self, cx: &mut Context<Self>) {
        self.factory = crate::base::agent_registry::default_factory(cx);
        let factories = crate::base::agent_registry::all_factories(cx);
        for factory in factories {
            let id = factory.descriptor().id.as_str().to_string();
            self.probe_agent_bg(&id, false, cx);
        }
        cx.emit(ClaudeStoreEvent::Changed);
        cx.notify();
    }

    /// Looks for every registered agent again (after installing, signing in, or changing
    /// settings).
    pub fn check(&mut self, cx: &mut Context<Self>) {
        self.factory = crate::base::agent_registry::default_factory(cx);
        self.cli = CliState::Checking;
        let factories = crate::base::agent_registry::all_factories(cx);
        for factory in factories {
            let id = factory.descriptor().id.as_str().to_string();
            self.probe_agent_bg(&id, true, cx);
        }
        cx.emit(ClaudeStoreEvent::Changed);
        cx.notify();
    }

    /// Probes a single registered agent by ID in the background, showing `Checking…`.
    pub fn check_agent(&mut self, agent_id: &str, cx: &mut Context<Self>) {
        self.probe_agent_bg(agent_id, true, cx);
    }

    fn probe_agent_bg(&mut self, agent_id: &str, show_checking: bool, cx: &mut Context<Self>) {
        let Some(factory) = crate::base::agent_registry::factory(agent_id, cx) else {
            return;
        };
        let id = agent_id.to_string();
        if show_checking || !self.agent_states.contains_key(&id) {
            let state = self.agent_states.entry(id.clone()).or_default();
            state.cli = CliState::Checking;
            if self.factory.descriptor().id.as_str() == id {
                self.cli = CliState::Checking;
            }
        }
        let agent_settings = crate::base::agent_registry::agent_settings(&id, cx);
        let check = cx.background_spawn(async move { probe_agent(&*factory, &agent_settings) });
        let task = cx.spawn(async move |this, cx| {
            let probed = check.await;
            this.update(cx, |this, cx| {
                this.set_agent_state(&id, probed, cx);
            })
            .ok();
        });
        self._agent_checks.insert(agent_id.to_string(), task);
        cx.emit(ClaudeStoreEvent::Changed);
        cx.notify();
    }

    /// "Sign In" started login in a terminal: the sign-in is checked every few seconds until it is
    /// there (or for a few minutes).
    pub fn watch_sign_in(&mut self, cx: &mut Context<Self>) {
        let id = self.factory.descriptor().id.as_str().to_string();
        self.watch_sign_in_for(&id, cx);
    }

    /// Polls sign-in for a specific agent while login runs in a terminal.
    pub fn watch_sign_in_for(&mut self, agent_id: &str, cx: &mut Context<Self>) {
        let Some(factory) = crate::base::agent_registry::factory(agent_id, cx) else {
            return;
        };
        let id = agent_id.to_string();
        let agent_settings = crate::base::agent_registry::agent_settings(&id, cx);
        self._sign_in = Some(cx.spawn(async move |this, cx| {
            let started = SystemTime::now();
            loop {
                cx.background_executor().timer(SIGN_IN_POLL).await;
                let factory = factory.clone();
                let agent_settings = agent_settings.clone();
                let probed = cx
                    .background_spawn(async move { probe_agent(&*factory, &agent_settings) })
                    .await;
                let ready = matches!(probed.cli, CliState::Ready { .. });
                let id_for_update = id.clone();
                let still_watched = this.update(cx, |this, cx| {
                    if ready || !this.is_agent_ready(&id_for_update) {
                        this.set_agent_state(&id_for_update, probed, cx);
                    }
                });
                let timed_out = started.elapsed().map_or(true, |spent| spent > SIGN_IN_WAIT);
                if ready || still_watched.is_err() || timed_out {
                    break;
                }
            }
        }));
    }

    fn set_agent_state(
        &mut self,
        agent_id: &str,
        mut state: AgentRuntimeState,
        cx: &mut Context<Self>,
    ) {
        let now_ready = matches!(state.cli, CliState::Ready { .. });
        // A probe lists no commands (and no models for Claude): those a session or the catalog
        // listed stay for the drafts.
        if now_ready && let Some(known) = self.agent_states.get(agent_id) {
            if state.models.is_empty() {
                state.models = known.models.clone();
            }
            if state.commands.is_empty() {
                state.commands = known.commands.clone();
            }
            if state.default_model.is_none() {
                state.default_model = known.default_model.clone();
            }
        }
        if now_ready && self.factory.descriptor().id.as_str() == agent_id {
            self._sign_in = None;
        }
        let is_default = self.factory.descriptor().id.as_str() == agent_id;
        if is_default {
            if !state.models.is_empty() {
                self.probed_models = state.models.clone();
            }
            self.cli = state.cli.clone();
        }
        if !matches!(state.cli, CliState::Checking) {
            note_ready(agent_id, now_ready, cx);
        }
        let configured_path = settings::agent_config(agent_id, cx).path;
        save_probe_state(agent_id, configured_path, &state);
        self.agent_states.insert(agent_id.to_string(), state);
        if now_ready {
            self.maybe_fetch_limits_for(agent_id, cx);
        }
        // Refresh saved history once an agent comes online (e.g. agy list_sessions).
        if now_ready {
            self.refresh_saved(cx);
        }
        cx.emit(ClaudeStoreEvent::Changed);
        cx.notify();
        self.restore(cx);
    }

    /// Triggers standalone limit fetches for every enabled ready agent that is allowed by the
    /// country check and doesn't have fresh limits yet.
    fn fetch_limits_for_ready_agents(&mut self, cx: &mut Context<Self>) {
        let ready_ids: Vec<String> = self
            .agent_states
            .iter()
            .filter(|(_, state)| matches!(state.cli, CliState::Ready { .. }))
            .map(|(id, _)| id.clone())
            .collect();
        for id in ready_ids {
            self.maybe_fetch_limits_for(&id, cx);
        }
    }

    /// Refreshes subscription limits in the background when `agent_id` supports standalone
    /// quota queries (e.g. Claude `get_usage`, Gemini `agy -p /usage`) and no fresh limits are
    /// cached yet.
    fn maybe_fetch_limits_for(&mut self, agent_id: &str, cx: &mut Context<Self>) {
        if self.limits_in_flight.contains(agent_id) {
            return;
        }
        if !settings::agent_config(agent_id, cx).enabled {
            return;
        }
        let Some(factory) = crate::base::agent_registry::factory(agent_id, cx) else {
            return;
        };
        if !factory.capabilities().rate_limits {
            return;
        }
        if !crate::base::region_guard::verdict_for(agent_id, cx).allows() {
            return;
        }
        let fresh = latest_limits_for(agent_id, cx)
            .is_some_and(|(at, _)| at.elapsed() < Duration::from_secs(60));
        if fresh {
            return;
        }
        self.limits_in_flight.insert(agent_id.to_string());
        let id = AgentId::from(agent_id);
        let id_done = agent_id.to_string();
        let agent_settings = crate::base::agent_registry::agent_settings(agent_id, cx);
        let task = cx.spawn(async move |this, cx| {
            let fetched = cx
                .background_spawn(async move { factory.fetch_limits(&agent_settings) })
                .await;
            let _ = cx.update(|cx| {
                if let Ok(Some(limits)) = fetched {
                    report_limits_for(id, limits, cx);
                }
            });
            let _ = this.update(cx, |this, _| {
                this.limits_in_flight.remove(&id_done);
            });
        });
        self._limits_fetches.insert(agent_id.to_string(), task);
    }

    /// Starts a session in the project root (the home folder without a project) with the defaults
    /// of the settings; `None` while no agent is ready.
    pub fn new_session(&mut self, cx: &mut Context<Self>) -> Option<Entity<ClaudeSession>> {
        self.new_session_for(None, None, cx)
    }

    /// Starts a draft session for `agent_id` (or the default enabled agent if `None`) in `mode`.
    pub fn new_session_for(
        &mut self,
        agent_id: Option<&str>,
        mode: Option<ModeRole>,
        cx: &mut Context<Self>,
    ) -> Option<Entity<ClaudeSession>> {
        let factory = if let Some(id) = agent_id {
            // A turned-off agent starts nothing.
            crate::base::agent_registry::factory(id, cx)
                .filter(|_| crate::base::agent_registry::agent_settings(id, cx).enabled)?
        } else {
            let default = crate::base::agent_registry::default_factory(cx);
            if self.is_agent_ready(default.descriptor().id.as_str()) {
                default
            } else if let Some(ready) = crate::base::agent_registry::enabled_factories(cx)
                .into_iter()
                .find(|f| self.is_agent_ready(f.descriptor().id.as_str()))
            {
                ready
            } else {
                default
            }
        };
        if !self.is_ready(cx) {
            return None;
        }
        let mut options = self.start_options_for(&factory, cx);
        let state = self
            .agent_states
            .get(factory.descriptor().id.as_str())
            .cloned()
            .unwrap_or_default();
        let modes_for_role = if state.modes.is_empty() {
            factory.default_modes()
        } else {
            state.modes.clone()
        };
        if let Some(role) = mode
            && let Some(found) = find_mode_by_role(&modes_for_role, role)
        {
            options.mode = Some(found.id.clone());
        }
        let plugins = self.plugins.clone();
        let session = cx.new(|cx| {
            let mut s = ClaudeSession::new(factory, options, plugins, cx);
            s.set_initial_probe(state.models, state.modes, state.efforts);
            s
        });
        self.add(session.clone(), cx);
        self.offer_catalog(&session, cx);
        Some(session)
    }

    /// Switches an unstarted draft session to `agent_id`, updating its model, mode, and effort
    /// options from that agent's probed state and persisted defaults.
    pub fn switch_draft_agent(
        &mut self,
        session: &Entity<ClaudeSession>,
        agent_id: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(factory) = crate::base::agent_registry::factory(agent_id, cx) else {
            return false;
        };
        let options = self.start_options_for(&factory, cx);
        let state = self.agent_states.get(agent_id).cloned().unwrap_or_default();
        let switched = session.update(cx, |s, cx| {
            s.switch_agent(
                factory,
                options,
                state.models,
                state.modes,
                state.efforts,
                cx,
            )
        });
        if switched {
            self.offer_catalog(session, cx);
            cx.emit(ClaudeStoreEvent::Changed);
            cx.notify();
        }
        switched
    }

    /// A draft shows what its agent offers before the process starts: the models and commands
    /// its agent last listed at once, then those the CLI lists for this project
    /// ([`AgentFactory::session_catalog`], Claude: `initialize` alone, 0.2 s). The CLI goes online
    /// when it starts, so it is asked only once the country check lets the agent go.
    fn offer_catalog(&mut self, session: &Entity<ClaudeSession>, cx: &mut Context<Self>) {
        let (agent_id, cwd) = {
            let session = session.read(cx);
            (
                session.agent_id().as_str().to_string(),
                session.model().info.cwd.clone(),
            )
        };
        if let Some(state) = self.agent_states.get(&agent_id) {
            let (models, commands, default_model) = (
                state.models.clone(),
                state.commands.clone(),
                state.default_model.clone(),
            );
            session.update(cx, |session, cx| {
                session.set_catalog(models, commands, default_model, cx)
            });
        }
        match crate::base::region_guard::gate_for(&agent_id, false, cx) {
            crate::base::region_guard::Gate::Go => self.fetch_catalog(&agent_id, cwd, cx),
            crate::base::region_guard::Gate::Wait => {
                let store = cx.entity().downgrade();
                let id = agent_id.clone();
                crate::base::region_guard::wait_for(&agent_id, cx, move |allowed, cx| {
                    if allowed.is_ok() {
                        store
                            .update(cx, |store, cx| store.fetch_catalog(&id, cwd, cx))
                            .ok();
                    }
                });
            }
            crate::base::region_guard::Gate::Refuse(_) => {}
        }
    }

    /// Asks `agent_id`'s CLI what a new session in `cwd` offers (a newer request replaces one
    /// still running).
    fn fetch_catalog(&mut self, agent_id: &str, cwd: PathBuf, cx: &mut Context<Self>) {
        let Some(factory) = crate::base::agent_registry::factory(agent_id, cx) else {
            return;
        };
        let agent_settings = crate::base::agent_registry::agent_settings(agent_id, cx);
        // A turned-off agent starts nothing, a missing one has nothing to ask.
        if !agent_settings.enabled || !self.is_agent_ready(agent_id) {
            return;
        }
        let id = agent_id.to_string();
        let listed =
            cx.background_spawn(async move { factory.session_catalog(&agent_settings, &cwd) });
        let task = cx.spawn(async move |this, cx| {
            if let Some(catalog) = listed.await {
                this.update(cx, |this, cx| this.take_catalog(&id, catalog, cx))
                    .ok();
            }
        });
        self._catalogs.insert(agent_id.to_string(), task);
    }

    /// `agent_id` listed what its sessions offer (the catalog, a session that started or whose
    /// commands changed): kept for its next drafts, here and after a restart (the probe cache),
    /// and shown in its drafts now.
    fn take_catalog(&mut self, agent_id: &str, catalog: SessionCatalog, cx: &mut Context<Self>) {
        let Some(state) = self.agent_states.get_mut(agent_id) else {
            return;
        };
        let news = !catalog.models.is_empty() && state.models != catalog.models
            || !catalog.commands.is_empty() && state.commands != catalog.commands
            || catalog.default_model.is_some() && state.default_model != catalog.default_model;
        if !news || !matches!(state.cli, CliState::Ready { .. }) {
            return;
        }
        if !catalog.models.is_empty() {
            state.models = catalog.models.clone();
        }
        if !catalog.commands.is_empty() {
            state.commands = catalog.commands.clone();
        }
        if catalog.default_model.is_some() {
            state.default_model = catalog.default_model.clone();
        }
        save_probe_state(agent_id, settings::agent_config(agent_id, cx).path, state);
        if self.factory.descriptor().id.as_str() == agent_id && !catalog.models.is_empty() {
            self.probed_models = catalog.models.clone();
        }
        let drafts: Vec<Entity<ClaudeSession>> = self
            .sessions
            .iter()
            .filter(|session| {
                let session = session.read(cx);
                session.is_draft() && session.agent_id().as_str() == agent_id
            })
            .cloned()
            .collect();
        for draft in drafts {
            let (models, commands, default_model) = (
                catalog.models.clone(),
                catalog.commands.clone(),
                catalog.default_model.clone(),
            );
            draft.update(cx, |draft, cx| {
                draft.set_catalog(models, commands, default_model, cx)
            });
        }
    }

    /// How a session of this window starts for `factory`: in the project root (the home folder
    /// without a project), with the defaults of the settings (no effort there — [`DEFAULT_EFFORT`]).
    fn start_options_for(&self, factory: &Arc<dyn AgentFactory>, cx: &App) -> SessionStartOptions {
        let agent_settings =
            crate::base::agent_registry::agent_settings(factory.descriptor().id.as_str(), cx);
        let cwd = self
            .root
            .clone()
            .or_else(flux_platform::paths::home)
            .unwrap_or_else(|| PathBuf::from("/"));
        let report_problems = agent_settings
            .custom
            .get("report_problems")
            .and_then(|v| v.as_bool())
            .unwrap_or_else(|| settings::claude(cx).report_problems);
        SessionStartOptions {
            cwd,
            model: agent_settings.model.clone(),
            effort: Some(session_effort(agent_settings.effort.as_deref())),
            mode: agent_settings.mode.clone(),
            report_edit_problems: report_problems,
            settings: agent_settings,
            ..SessionStartOptions::default()
        }
    }

    fn add(&mut self, session: Entity<ClaudeSession>, cx: &mut Context<Self>) {
        self.track(session.clone(), cx);
        cx.emit(ClaudeStoreEvent::SessionAdded(session));
        cx.notify();
    }

    /// One of the window's sessions from now on.
    fn track(&mut self, session: Entity<ClaudeSession>, cx: &mut Context<Self>) {
        let subscription = cx.subscribe(&session, Self::on_session_event);
        self.subscriptions.push((session.clone(), subscription));
        self.sessions.push(session);
    }

    /// The project's saved sessions across all enabled agents, the most recent first (the history
    /// popup and console), read in the background.
    pub fn history(&self, cx: &mut Context<Self>) -> Task<Vec<SavedSession>> {
        let Some(root) = self.root.clone() else {
            return Task::ready(Vec::new());
        };
        let targets: Vec<(Arc<dyn AgentFactory>, AgentSettings)> =
            crate::base::agent_registry::enabled_factories(cx)
                .into_iter()
                .map(|factory| {
                    let s = agent_registry::agent_settings(factory.descriptor().id.as_str(), cx);
                    (factory, s)
                })
                .collect();
        cx.background_spawn(async move {
            let mut all = Vec::new();
            for (factory, agent_settings) in targets {
                if let Ok(mut list) = factory.list_sessions(&agent_settings, &root) {
                    all.append(&mut list);
                }
            }
            history::apply_custom_titles(&mut all);
            all.sort_by_key(|a| std::cmp::Reverse(a.modified));
            all
        })
    }

    /// A saved session back in a tab (the history, Flux restarting): the open one when it is
    /// already open; `None` while `claude` isn't ready.
    pub fn resume(
        &mut self,
        saved: &SavedSession,
        cx: &mut Context<Self>,
    ) -> Option<Entity<ClaudeSession>> {
        if let Some(open) = self.open_session(&saved.id, cx) {
            return Some(open);
        }
        let session = self.resumed_session(saved, cx)?;
        self.add(session.clone(), cx);
        Some(session)
    }

    /// A saved session back in the editor's tabs, where a context keeps it (part 10.3): as the
    /// sessions a project reopens with — its process starts once its chat is shown. An open one
    /// stays where it is. False while `claude` isn't ready.
    pub(crate) fn reopen(
        &mut self,
        saved: &SavedSession,
        active: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.open_session(&saved.id, cx).is_some() {
            return true;
        }
        let Some(session) = self.resumed_session(saved, cx) else {
            return false;
        };
        self.track(session.clone(), cx);
        cx.emit(ClaudeStoreEvent::SessionRestored {
            session,
            place: SessionPlace::Editor,
            active,
        });
        cx.emit(ClaudeStoreEvent::Changed);
        cx.notify();
        true
    }

    /// A session for remote work (API 0.6/0.7, [`crate::agents::hub`]): a new one for `agent_id`
    /// (or the default enabled agent when `None`) in `mode`, or a saved one resumed (an open one
    /// is returned as it is). Its chat joins the editor's tabs without coming into sight — the
    /// user's tab and focus stay. `None` while the target agent isn't ready.
    pub(crate) fn remote_session(
        &mut self,
        agent_id: Option<&str>,
        saved: Option<&SavedSession>,
        mode: Option<ModeRole>,
        cx: &mut Context<Self>,
    ) -> Option<Entity<ClaudeSession>> {
        let session = match saved {
            Some(saved) => {
                if let Some(open) = self.open_session(&saved.id, cx) {
                    return Some(open);
                }
                self.resumed_session(saved, cx)?
            }
            None => {
                let factory = if let Some(id) = agent_id {
                    let f = crate::base::agent_registry::factory(id, cx)?;
                    // A turned-off agent starts nothing, even when its CLI is ready.
                    if !self.is_agent_ready(id)
                        || !crate::base::agent_registry::agent_settings(id, cx).enabled
                    {
                        return None;
                    }
                    f
                } else {
                    let default = crate::base::agent_registry::default_enabled_factory(cx)?;
                    if self.is_agent_ready(default.descriptor().id.as_str()) {
                        default
                    } else {
                        crate::base::agent_registry::enabled_factories(cx)
                            .into_iter()
                            .find(|f| self.is_agent_ready(f.descriptor().id.as_str()))?
                    }
                };
                let mut options = self.start_options_for(&factory, cx);
                let state = self
                    .agent_states
                    .get(factory.descriptor().id.as_str())
                    .cloned()
                    .unwrap_or_default();
                let modes_for_role = if state.modes.is_empty() {
                    factory.default_modes()
                } else {
                    state.modes.clone()
                };
                if let Some(role) = mode
                    && let Some(found) = find_mode_by_role(&modes_for_role, role)
                {
                    options.mode = Some(found.id.clone());
                }
                let plugins = self.plugins.clone();
                cx.new(|cx| {
                    let mut s = ClaudeSession::new(factory, options, plugins, cx);
                    s.set_initial_probe(state.models, state.modes, state.efforts);
                    s
                })
            }
        };
        self.track(session.clone(), cx);
        cx.emit(ClaudeStoreEvent::SessionRestored {
            session: session.clone(),
            place: SessionPlace::Editor,
            active: false,
        });
        cx.emit(ClaudeStoreEvent::Changed);
        cx.notify();
        Some(session)
    }

    /// The live session with this CLI id — a new one's too, before its first turn
    /// ([`ClaudeSession::cli_id`]).
    pub(crate) fn live_session(&self, id: &str, cx: &App) -> Option<Entity<ClaudeSession>> {
        self.sessions
            .iter()
            .find(|session| session.read(cx).cli_id() == Some(id))
            .cloned()
    }

    /// The open session with this id.
    fn open_session(&self, id: &str, cx: &App) -> Option<Entity<ClaudeSession>> {
        self.sessions
            .iter()
            .find(|session| session.read(cx).session_id() == Some(id))
            .cloned()
    }

    /// A saved session as a new entity of the window, its title known before the transcript is
    /// read; not yet among the sessions.
    fn resumed_session(
        &self,
        saved: &SavedSession,
        cx: &mut Context<Self>,
    ) -> Option<Entity<ClaudeSession>> {
        if !self.is_ready(cx) {
            return None;
        }
        let factory = crate::base::agent_registry::factory(saved.agent_id.as_str(), cx)
            .unwrap_or_else(|| self.factory.clone());
        let mut options = self.start_options_for(&factory, cx);
        options.session_id = Some(saved.id.clone());
        options.resume = true;
        let title = saved.title.clone();
        let plugins = self.plugins.clone();
        Some(cx.new(|cx| {
            let mut session = ClaudeSession::resumed(factory, options, plugins, cx);
            session.set_title_hint(title);
            session
        }))
    }

    /// Brings back the sessions the root had open when it last closed: each ready, enabled agent
    /// its own. The others wait in [`Self::pending_open`] for their agent.
    fn restore(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        if self.pending_open.is_none() {
            let open = history::load_open(&root);
            self.saved_open = Some(open.clone());
            self.pending_open = Some(if settings::claude(cx).restore_sessions {
                open
            } else {
                OpenSessions::default()
            });
        }
        let Some(pending) = &self.pending_open else {
            return;
        };
        let agents: BTreeSet<String> = pending
            .sessions
            .iter()
            .map(|(id, _)| open_agent(pending, id).to_string())
            .collect();
        for agent_id in agents {
            self.restore_agent(&agent_id, &root, cx);
        }
    }

    /// Lists `agent_id`'s transcripts to bring its remembered sessions back, when it is enabled and
    /// ready and isn't being listed already.
    fn restore_agent(&mut self, agent_id: &str, root: &Path, cx: &mut Context<Self>) {
        if self._restores.contains_key(agent_id)
            || !self.is_agent_ready(agent_id)
            || !crate::base::agent_registry::agent_settings(agent_id, cx).enabled
        {
            return;
        }
        let Some(factory) = crate::base::agent_registry::all_factories(cx)
            .into_iter()
            .find(|factory| factory.descriptor().id.as_str() == agent_id)
        else {
            return;
        };
        let agent_settings = crate::base::agent_registry::agent_settings(agent_id, cx);
        let root = root.to_path_buf();
        let list = cx.background_spawn(async move {
            let mut listed = factory.list_sessions(&agent_settings, &root)?;
            history::apply_custom_titles(&mut listed);
            Ok(listed)
        });
        let id = agent_id.to_string();
        let task = cx.spawn(async move |this, cx| {
            let listed = list.await;
            this.update(cx, |this, cx| this.bring_back(&id, listed, cx))
                .ok();
        });
        self._restores.insert(agent_id.to_string(), task);
    }

    /// `agent_id`'s transcripts are listed: its remembered sessions come back in their places. A
    /// failed listing keeps them remembered, to be tried when the agent is next found ready.
    fn bring_back(
        &mut self,
        agent_id: &str,
        listed: Result<Vec<SavedSession>, flux_agent::AgentError>,
        cx: &mut Context<Self>,
    ) {
        self._restores.remove(agent_id);
        let saved = match listed {
            Ok(saved) => saved,
            Err(error) => {
                eprintln!("flux: {agent_id}: can't list sessions to reopen: {error}");
                return;
            }
        };
        // Turned off or signed out meanwhile: they wait for the agent again.
        if !self.is_agent_ready(agent_id)
            || !crate::base::agent_registry::agent_settings(agent_id, cx).enabled
        {
            return;
        }
        let Some(pending) = &mut self.pending_open else {
            return;
        };
        // Those no longer listed were deleted: they go.
        let open = take_agent_sessions(pending, agent_id);
        for (id, place) in &open.sessions {
            let Some(saved) = saved.iter().find(|saved| &saved.id == id) else {
                continue;
            };
            if self.open_session(id, cx).is_some() {
                continue;
            }
            let Some(session) = self.resumed_session(saved, cx) else {
                continue;
            };
            self.track(session.clone(), cx);
            cx.emit(ClaudeStoreEvent::SessionRestored {
                session,
                place: *place,
                active: open.active.as_deref() == Some(id.as_str()),
            });
        }
        cx.emit(ClaudeStoreEvent::Changed);
        cx.notify();
    }

    /// The window's open sessions of the project changed (which, their order, where): saved for
    /// the next start with the remembered ones not back yet — only once those were read, and only
    /// when something changed.
    pub fn persist(&mut self, open: OpenSessions) {
        let Some(root) = &self.root else {
            return;
        };
        let Some(pending) = &mut self.pending_open else {
            return;
        };
        let open = with_pending(open, pending);
        if self.saved_open.as_ref() == Some(&open) {
            return;
        }
        history::save_open(root, &open);
        self.saved_open = Some(open);
    }

    /// Ends a session: its process stops, its chat goes.
    pub fn close_session(&mut self, session: &Entity<ClaudeSession>, cx: &mut Context<Self>) {
        session.update(cx, |session, cx| {
            session.end_plugin_calls_on_close(cx);
            session.shutdown();
        });
        let agent_id = session.read(cx).agent_id().clone();
        region_guard::note_working_for(agent_id.as_str(), session.entity_id(), false, cx);
        self.sessions.retain(|known| known != session);
        self.subscriptions.retain(|(known, _)| known != session);
        self.busy.remove(&session.entity_id());
        self.finished.remove(&session.entity_id());
        self.unseen.remove(&session.entity_id());
        self.worked.remove(&session.entity_id());
        if let Some(id) = session.read(cx).session_id() {
            self.console_ids.retain(|known| known != id);
        }
        crate::agents::system_notify::withdraw(session.entity_id());
        cx.emit(ClaudeStoreEvent::SessionRemoved(session.clone()));
        cx.emit(ClaudeStoreEvent::Changed);
        cx.notify();
    }

    fn on_session_event(
        &mut self,
        session: Entity<ClaudeSession>,
        event: &SessionEvent,
        cx: &mut Context<Self>,
    ) {
        let id = session.entity_id();
        self.keep_order(cx);
        match event {
            SessionEvent::PendingAdded(request) => {
                crate::agents::system_notify::session_waits(&session, cx);
                cx.emit(ClaudeStoreEvent::Attention {
                    session,
                    request: request.clone(),
                })
            }
            SessionEvent::PendingRemoved(request) => {
                crate::agents::system_notify::withdraw(id);
                cx.emit(ClaudeStoreEvent::Resolved {
                    session,
                    request: request.clone(),
                })
            }
            SessionEvent::Status => {
                if session.read(cx).model().is_working() {
                    self.busy.insert(id);
                }
                cx.emit(ClaudeStoreEvent::Changed);
            }
            SessionEvent::Idle => {
                if self.busy.remove(&id) {
                    let is_error = last_turn_failed(&session, cx);
                    self.finished.insert(id, Instant::now());
                    self.worked.insert(id, SystemTime::now());
                    // Seen right away when its chat is in sight (the window says so).
                    self.unseen.insert(id);
                    crate::agents::system_notify::session_finished(&session, is_error, cx);
                    cx.emit(ClaudeStoreEvent::Finished { session, is_error });
                    self.refresh_saved(cx);
                }
                cx.emit(ClaudeStoreEvent::Changed);
            }
            SessionEvent::FilesChanged(paths) => {
                cx.emit(ClaudeStoreEvent::FilesChanged(paths.clone()))
            }
            // Every window shows them: each store follows `LatestLimits`.
            SessionEvent::Limits => {
                let (agent_id, limits) = {
                    let s = session.read(cx);
                    (s.agent_id().clone(), s.model().limits.clone())
                };
                if let Some(limits) = limits {
                    report_limits_for(agent_id, limits, cx);
                }
            }
            SessionEvent::Exited => {
                self.busy.remove(&id);
                let model = session.read(cx).model();
                if let Status::Exited { code } = model.status
                    && code != Some(0)
                {
                    let stderr = model
                        .entries
                        .iter()
                        .rev()
                        .find_map(|entry| match &entry.kind {
                            EntryKind::Notice(Notice::Exited { stderr, .. }) => {
                                Some(stderr.clone())
                            }
                            _ => None,
                        })
                        .unwrap_or_default();
                    crate::agents::system_notify::session_finished(&session, true, cx);
                    cx.emit(ClaudeStoreEvent::Failed {
                        session,
                        code,
                        stderr,
                    });
                }
                cx.emit(ClaudeStoreEvent::Changed);
            }
            SessionEvent::Title => {
                self.sync_saved_title(&session, cx);
                cx.emit(ClaudeStoreEvent::Changed);
            }
            SessionEvent::Catalog => {
                let (agent_id, catalog) = {
                    let session = session.read(cx);
                    let model = session.model();
                    (
                        session.agent_id().as_str().to_string(),
                        SessionCatalog {
                            models: model.models.clone(),
                            commands: model.commands.clone(),
                            default_model: session.default_model().map(str::to_string),
                        },
                    )
                };
                self.take_catalog(&agent_id, catalog, cx);
            }
            SessionEvent::ToolCall {
                request,
                tool,
                input,
            } => cx.emit(ClaudeStoreEvent::ToolCall {
                session,
                request: request.clone(),
                tool: tool.clone(),
                input: input.clone(),
            }),
            SessionEvent::EditHook { request, path } => cx.emit(ClaudeStoreEvent::EditHook {
                session,
                request: request.clone(),
                path: path.clone(),
            }),
            // The chat puts unsent messages back into its field.
            SessionEvent::Changed | SessionEvent::TurnFinished { .. } | SessionEvent::Unsent(_) => {
            }
        }
        self.update_ticker(cx);
        // A new session got its id, a turn started: "Now" as it is now (not on every streamed
        // change).
        if matches!(
            event,
            SessionEvent::Status | SessionEvent::Idle | SessionEvent::Title
        ) {
            self.persist_console(cx);
        }
        cx.notify();
    }

    /// Updates cached saved-history and unloaded-placeholder entries immediately when a live
    /// session changes its title so the console doesn't flash the previous name before the next
    /// background refresh.
    fn sync_saved_title(&mut self, session: &Entity<ClaudeSession>, cx: &App) {
        let (agent_id, id, title) = {
            let session = session.read(cx);
            (
                session.agent_id().clone(),
                session.cli_id().map(str::to_string),
                session.model().info.title.clone(),
            )
        };
        let (Some(id), Some(title)) = (id, title) else {
            return;
        };
        if let Some(saved) = &mut self.saved {
            for item in saved.iter_mut() {
                if item.id == id && item.agent_id == agent_id {
                    item.title = title.clone();
                }
            }
        }
        if let Some(placeholder) = self.placeholders.get_mut(&id)
            && placeholder.agent_id == agent_id
        {
            placeholder.title = title;
        }
    }
}

/// Whether the session's last turn ended with an error.
fn last_turn_failed(session: &Entity<ClaudeSession>, cx: &App) -> bool {
    session
        .read(cx)
        .model()
        .entries
        .iter()
        .rev()
        .find_map(|entry| match &entry.kind {
            EntryKind::TurnEnd(summary) => Some(summary.is_error),
            _ => None,
        })
        .unwrap_or(false)
}

/// What the Claude window and the guide say when Git Bash is missing (Windows).
pub fn git_bash_note() -> &'static str {
    tr(
        "On Windows, Claude Code runs its commands in Git Bash, which comes with Git for Windows. Install it from git-scm.com, then check again.",
    )
}

/// Probes an agent factory on a background thread and returns its full [`AgentRuntimeState`].
pub(crate) fn probe_agent(
    factory: &dyn AgentFactory,
    settings: &AgentSettings,
) -> AgentRuntimeState {
    #[cfg(feature = "scenario")]
    if std::env::var_os("FLUX_SCENARIO_CLAUDE_MISSING").is_some()
        && factory.descriptor().id.as_str() == "claude"
    {
        return AgentRuntimeState {
            cli: CliState::Missing,
            ..AgentRuntimeState::default()
        };
    }
    let status = factory.probe(settings);
    let (tier, models, modes, efforts) = match &status {
        AgentStatus::Ready {
            tier,
            models,
            modes,
            efforts,
            ..
        } => (tier.clone(), models.clone(), modes.clone(), efforts.clone()),
        _ => (None, Vec::new(), Vec::new(), Vec::new()),
    };
    AgentRuntimeState {
        cli: CliState::from_status(status),
        tier,
        models,
        modes,
        efforts,
        commands: Vec::new(),
        default_model: None,
    }
}

/// What a question for the user is, for its notification's title, with the session's agent name.
pub fn attention_title_for(agent_name: &str, kind: &PendingKind) -> String {
    match kind {
        PendingKind::Tool | PendingKind::Edit(_) => {
            trf("{0} needs your permission", &[&agent_name])
        }
        PendingKind::Questions(_) => trf("{0} asks a question", &[&agent_name]),
        PendingKind::Plan { .. } => trf("{0}'s plan is ready", &[&agent_name]),
    }
}

/// A mention of a file and its lines as the CLI reads it: `@src/main.rs`, `@src/main.rs#L12`,
/// `@src/main.rs#L12-20` (1-based, inclusive).
pub fn mention(path: &str, lines: Option<(usize, usize)>) -> String {
    match lines {
        None => format!("@{path}"),
        Some((first, last)) if first == last => format!("@{path}#L{first}"),
        Some((first, last)) => format!("@{path}#L{first}-{last}"),
    }
}

/// Subscription limits per agent, and when they arrived: one global map across all windows.
#[derive(Default)]
pub(crate) struct LatestLimits(HashMap<AgentId, (Instant, RateLimits)>);

impl Global for LatestLimits {}

/// Newest limits for a specific agent.
#[allow(dead_code)]
pub fn limits_for<'a>(agent_id: &str, cx: &'a App) -> Option<&'a RateLimits> {
    latest_limits_for(agent_id, cx).map(|(_, limits)| limits)
}

/// Newest limits for `agent_id` and when they came.
pub(crate) fn latest_limits_for<'a>(
    agent_id: &str,
    cx: &'a App,
) -> Option<(Instant, &'a RateLimits)> {
    let (at, limits) = cx.try_global::<LatestLimits>()?.0.get(agent_id)?;
    Some((*at, limits))
}

/// Seeds cached limits from disk with a stale timestamp so they render immediately while still
/// triggering a fresh background fetch once the region check allows.
fn seed_cached_limits(agent_id: AgentId, limits: RateLimits, cx: &mut App) {
    let stale = Instant::now()
        .checked_sub(Duration::from_secs(120))
        .unwrap_or_else(Instant::now);
    let mut map = cx
        .try_global::<LatestLimits>()
        .map(|g| g.0.clone())
        .unwrap_or_default();
    map.insert(agent_id, (stale, limits));
    cx.set_global(LatestLimits(map));
}

/// Publishes new limits for `agent_id`: every window and remote plugin sees them.
pub(crate) fn report_limits_for(agent_id: AgentId, limits: RateLimits, cx: &mut App) {
    save_cached_limits(agent_id.as_str(), &limits);
    let mut map = cx
        .try_global::<LatestLimits>()
        .map(|g| g.0.clone())
        .unwrap_or_default();
    map.insert(agent_id, (Instant::now(), limits));
    cx.set_global(LatestLimits(map));
}

/// The effort of a session when Settings → Agents sets none (the author's call, 2026-12-03). A
/// model without effort levels ignores it (checked with Claude Code 2.1.292 and Haiku 4.5).
pub(crate) const DEFAULT_EFFORT: &str = "high";

/// A session's effort: the one in Settings → Agents, else [`DEFAULT_EFFORT`].
fn session_effort(configured: Option<&str>) -> String {
    configured.unwrap_or(DEFAULT_EFFORT).to_string()
}

/// The agents whose CLI the last probe of any window found ready (installed and signed in).
#[derive(Default)]
pub(crate) struct ReadyAgents(HashSet<String>);

impl ReadyAgents {
    pub(crate) fn contains(&self, agent_id: &str) -> bool {
        self.0.contains(agent_id)
    }
}

impl Global for ReadyAgents {}

/// Notes whether `agent_id` is ready for [`connected_factories`] (observers hear only a change).
fn note_ready(agent_id: &str, ready: bool, cx: &mut App) {
    let known = cx
        .try_global::<ReadyAgents>()
        .is_some_and(|agents| agents.0.contains(agent_id));
    if known == ready {
        return;
    }
    let mut agents = cx
        .try_global::<ReadyAgents>()
        .map(|agents| agents.0.clone())
        .unwrap_or_default();
    if ready {
        agents.insert(agent_id.to_string());
    } else {
        agents.remove(agent_id);
    }
    cx.set_global(ReadyAgents(agents));
}

/// The agents a new session can go to: turned on in Settings → Agents and ready. A draft offers
/// only these: none — to connect one, one — no choice between agents.
pub(crate) fn connected_factories(cx: &App) -> Vec<Arc<dyn AgentFactory>> {
    let Some(ready) = cx.try_global::<ReadyAgents>() else {
        return Vec::new();
    };
    crate::base::agent_registry::enabled_factories(cx)
        .into_iter()
        .filter(|factory| ready.0.contains(factory.descriptor().id.as_str()))
        .collect()
}

/// The agent of a remembered open session (`"claude"` for those saved before there were others).
fn open_agent<'a>(open: &'a OpenSessions, id: &str) -> &'a str {
    open.agents.get(id).map_or("claude", String::as_str)
}

/// Takes `agent_id`'s sessions out of `pending`, in their order, with the active one among them.
fn take_agent_sessions(pending: &mut OpenSessions, agent_id: &str) -> OpenSessions {
    let (taken, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut pending.sessions)
        .into_iter()
        .partition(|(id, _)| open_agent(pending, id) == agent_id);
    pending.sessions = kept;
    let active = pending
        .active
        .take_if(|active| taken.iter().any(|(id, _)| id == active));
    let agents = taken
        .iter()
        .filter_map(|(id, _)| pending.agents.remove_entry(id))
        .collect();
    OpenSessions {
        sessions: taken,
        active,
        agents,
    }
}

/// What is saved for the root: the window's open sessions, then the remembered ones whose agent
/// hasn't brought them back yet. A remembered one the window has open itself (reopened from the
/// history) is the window's from now on and leaves `pending`.
fn with_pending(mut open: OpenSessions, pending: &mut OpenSessions) -> OpenSessions {
    let in_window = |id: &String| open.sessions.iter().any(|(known, _)| known == id);
    pending.sessions.retain(|(id, _)| !in_window(id));
    pending.agents.retain(|id, _| !in_window(id));
    if pending.active.as_ref().is_some_and(in_window) {
        pending.active = None;
    }
    open.sessions.extend(pending.sessions.iter().cloned());
    open.agents.extend(
        pending
            .agents
            .iter()
            .map(|(id, agent)| (id.clone(), agent.clone())),
    );
    if open.active.is_none() {
        open.active = pending.active.clone();
    }
    open
}

// --- Persistent probe & limits cache (`agent-probe-cache.json`) ---

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct ProbeCache {
    #[serde(default)]
    agents: BTreeMap<String, CachedAgent>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct CachedAgent {
    #[serde(default)]
    configured_path: Option<PathBuf>,
    executable: PathBuf,
    version: String,
    #[serde(default)]
    account: Option<String>,
    #[serde(default)]
    tier: Option<String>,
    #[serde(default)]
    models: Vec<ModelOption>,
    #[serde(default)]
    modes: Vec<ModeOption>,
    #[serde(default)]
    efforts: Vec<EffortOption>,
    #[serde(default)]
    commands: Vec<SlashCommand>,
    #[serde(default)]
    default_model: Option<String>,
    #[serde(default)]
    limits: Option<RateLimits>,
}

impl CachedAgent {
    fn to_runtime_state(&self) -> AgentRuntimeState {
        AgentRuntimeState {
            cli: CliState::Ready {
                executable: self.executable.clone(),
                version: self.version.clone(),
                account: self.account.clone(),
            },
            tier: self.tier.clone(),
            models: self.models.clone(),
            modes: self.modes.clone(),
            efforts: self.efforts.clone(),
            commands: self.commands.clone(),
            default_model: self.default_model.clone(),
        }
    }
}

fn probe_cache_path() -> Option<PathBuf> {
    if let Some(custom) = std::env::var_os("FLUX_AGENT_CACHE").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(custom));
    }
    if std::env::var_os("FLUX_SCENARIO").is_some() {
        return None;
    }
    let home = flux_platform::paths::home()?;
    Some(flux_platform::paths::support_dir_in(&home).join("agent-probe-cache.json"))
}

fn load_probe_cache() -> ProbeCache {
    let Some(path) = probe_cache_path() else {
        return ProbeCache::default();
    };
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn write_probe_cache(cache: &ProbeCache) {
    let Some(path) = probe_cache_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(cache) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

/// Keeps the probe cache in step with a finished probe of `agent_id`.
fn save_probe_state(agent_id: &str, configured_path: Option<PathBuf>, state: &AgentRuntimeState) {
    let mut cache = load_probe_cache();
    if update_probe_cache(&mut cache, agent_id, configured_path, state) {
        write_probe_cache(&cache);
    }
}

/// A ready agent is remembered (its last limits kept); one found missing, signed out or failing is
/// forgotten — else the next start would show it ready from the cache, ask it for its limits and
/// tell plugins it is ready. A probe still running changes nothing. True when the cache changed.
fn update_probe_cache(
    cache: &mut ProbeCache,
    agent_id: &str,
    configured_path: Option<PathBuf>,
    state: &AgentRuntimeState,
) -> bool {
    match &state.cli {
        CliState::Checking => false,
        CliState::Ready {
            executable,
            version,
            account,
        } => {
            let limits = cache
                .agents
                .get(agent_id)
                .and_then(|entry| entry.limits.clone());
            cache.agents.insert(
                agent_id.to_string(),
                CachedAgent {
                    configured_path,
                    executable: executable.clone(),
                    version: version.clone(),
                    account: account.clone(),
                    tier: state.tier.clone(),
                    models: state.models.clone(),
                    modes: state.modes.clone(),
                    efforts: state.efforts.clone(),
                    commands: state.commands.clone(),
                    default_model: state.default_model.clone(),
                    limits,
                },
            );
            true
        }
        _ => cache.agents.remove(agent_id).is_some(),
    }
}

fn save_cached_limits(agent_id: &str, limits: &RateLimits) {
    let mut cache = load_probe_cache();
    if let Some(entry) = cache.agents.get_mut(agent_id) {
        entry.limits = Some(limits.clone());
        write_probe_cache(&cache);
    }
}

/// Returns the cached runtime state for `agent_id` if its configured path matches and the binary
/// still exists on disk.
pub(crate) fn cached_agent_state(
    agent_id: &str,
    configured_path: Option<&Path>,
) -> Option<AgentRuntimeState> {
    let cache = load_probe_cache();
    let entry = cache.agents.get(agent_id)?;
    if entry.configured_path.as_deref() != configured_path || !entry.executable.exists() {
        return None;
    }
    Some(entry.to_runtime_state())
}

/// How full a limit window is, for its color in the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitLevel {
    Normal,
    /// 80% and more.
    Warning,
    /// 95% and more.
    Critical,
}

pub fn limit_level(utilization: f32) -> LimitLevel {
    if utilization >= 0.95 {
        LimitLevel::Critical
    } else if utilization >= 0.8 {
        LimitLevel::Warning
    } else {
        LimitLevel::Normal
    }
}

/// A limit window's share in percent, as the CLI's `/usage` rounds it.
pub fn percent(utilization: f32) -> u32 {
    (utilization.clamp(0., 1.) * 100.).round() as u32
}

/// When a limit window resets, relative to `now`: "in 3 h 12 min", "in 4 days".
pub fn resets_in(at: SystemTime, now: SystemTime) -> String {
    let left = at.duration_since(now).unwrap_or_default().as_secs();
    let minutes = left.div_ceil(60);
    if minutes < 60 {
        return trf("in {0} min", &[&minutes.max(1)]);
    }
    let hours = minutes / 60;
    if hours < 48 {
        let rest = minutes % 60;
        return if rest == 0 {
            trf("in {0} h", &[&hours])
        } else {
            trf("in {0} h {1} min", &[&hours, &rest])
        };
    }
    trf("in {0} days", &[&hours.div_ceil(24)])
}

/// Shortens in the middle: "start…end".
pub fn shorten(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let keep = max_chars.saturating_sub(1);
    let head = keep.div_ceil(2);
    let tail = keep - head;
    let start: String = text.chars().take(head).collect();
    let end: String = text.chars().skip(count - tail).collect();
    format!("{start}…{end}")
}

/// A path for a shell command line: as it is when it has nothing special, else in single quotes.
pub fn shell_quote(text: &str) -> String {
    let plain = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+=:@%,".contains(c));
    if plain {
        text.to_string()
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

/// Formats a [`TerminalCommand`] for the terminal's shell.
pub fn format_terminal_command(cmd: &TerminalCommand) -> String {
    let program = cmd.program.to_string_lossy();
    let args: Vec<&str> = cmd.args.iter().map(String::as_str).collect();
    terminal_command(&program, &args)
}

/// A command line for the terminal's shell that runs `program` with `args`: POSIX quoting for the
/// shells of macOS; on Windows PowerShell's, the terminal's shell there.
pub fn terminal_command(program: &str, args: &[&str]) -> String {
    terminal_command_for(program, args, cfg!(windows))
}

/// [`terminal_command`] for PowerShell (`powershell`) or a POSIX shell. PowerShell runs a quoted
/// path only after its call operator: `& 'C:\My Tools\claude.exe' auth login`.
fn terminal_command_for(program: &str, args: &[&str], powershell: bool) -> String {
    let quote = |text: &str| match powershell {
        true => powershell_quote(text),
        false => shell_quote(text),
    };
    let mut line = match powershell {
        true => format!("& {}", quote(program)),
        false => quote(program),
    };
    for arg in args {
        line.push(' ');
        line.push_str(&quote(arg));
    }
    line
}

/// A word for PowerShell: as it is when it has nothing special, else in single quotes (a quote
/// inside doubled).
fn powershell_quote(text: &str) -> String {
    let plain = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/\\._-:".contains(c));
    if plain {
        text.to_string()
    } else {
        format!("'{}'", text.replace('\'', "''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_without_an_effort_in_the_settings_thinks_high() {
        assert_eq!(session_effort(None), "high");
        assert_eq!(session_effort(Some("max")), "max");
    }

    fn open_of(entries: &[(&str, &str)], active: Option<&str>) -> OpenSessions {
        OpenSessions {
            sessions: entries
                .iter()
                .map(|(id, _)| (id.to_string(), SessionPlace::Editor))
                .collect(),
            active: active.map(str::to_string),
            agents: entries
                .iter()
                .map(|(id, agent)| (id.to_string(), agent.to_string()))
                .collect(),
        }
    }

    #[test]
    fn tabs_of_an_agent_not_back_yet_are_kept() {
        let mut pending = open_of(
            &[("c1", "claude"), ("g1", "gemini"), ("c2", "claude")],
            Some("g1"),
        );
        // Claude is ready first: its tabs come back, Gemini's wait.
        let claude = take_agent_sessions(&mut pending, "claude");
        assert_eq!(claude, open_of(&[("c1", "claude"), ("c2", "claude")], None));
        assert_eq!(pending, open_of(&[("g1", "gemini")], Some("g1")));
        // The window saves its tabs (one closed meanwhile): Gemini's stay in what is saved.
        let saved = with_pending(open_of(&[("c2", "claude")], None), &mut pending);
        assert_eq!(
            saved,
            open_of(&[("c2", "claude"), ("g1", "gemini")], Some("g1"))
        );
        assert_eq!(pending, open_of(&[("g1", "gemini")], Some("g1")));
        // Gemini's tab reopened from the history is the window's from then on.
        let saved = with_pending(open_of(&[("g1", "gemini")], None), &mut pending);
        assert_eq!(saved, open_of(&[("g1", "gemini")], None));
        assert_eq!(pending, OpenSessions::default());
    }

    #[test]
    fn sessions_saved_before_other_agents_are_claudes() {
        let mut pending = open_of(&[("g1", "gemini")], None);
        pending
            .sessions
            .insert(0, ("old".to_string(), SessionPlace::Editor));
        assert_eq!(open_agent(&pending, "old"), "claude");
        let claude = take_agent_sessions(&mut pending, "claude");
        assert_eq!(
            claude.sessions,
            vec![("old".to_string(), SessionPlace::Editor)]
        );
        assert_eq!(pending, open_of(&[("g1", "gemini")], None));
    }

    fn runtime(cli: CliState) -> AgentRuntimeState {
        AgentRuntimeState {
            cli,
            ..AgentRuntimeState::default()
        }
    }

    #[test]
    fn an_agent_no_longer_ready_leaves_the_probe_cache() {
        let ready = runtime(CliState::Ready {
            executable: PathBuf::from("/usr/local/bin/agy"),
            version: "1.0".into(),
            account: Some("me@example.com".into()),
        });
        let mut cache = ProbeCache::default();
        assert!(update_probe_cache(&mut cache, "gemini", None, &ready));
        if let Some(entry) = cache.agents.get_mut("gemini") {
            entry.limits = Some(RateLimits {
                status: flux_agent::LimitStatus::Allowed,
                five_hour: None,
                seven_day: None,
                groups: Vec::new(),
            });
        }
        // A new probe keeps the last limits.
        assert!(update_probe_cache(&mut cache, "gemini", None, &ready));
        assert!(cache.agents["gemini"].limits.is_some());
        // The agent's remembered default model round-trips through the probe cache.
        let mut with_default = ready.clone();
        with_default.default_model = Some("gemini-4-neon".into());
        assert!(update_probe_cache(
            &mut cache,
            "gemini",
            None,
            &with_default
        ));
        let json = serde_json::to_string(&cache).unwrap();
        let restored: ProbeCache = serde_json::from_str(&json).unwrap();
        assert_eq!(
            restored.agents["gemini"]
                .to_runtime_state()
                .default_model
                .as_deref(),
            Some("gemini-4-neon")
        );
        // Still checking: nothing changes.
        assert!(!update_probe_cache(
            &mut cache,
            "gemini",
            None,
            &runtime(CliState::Checking)
        ));
        assert!(cache.agents.contains_key("gemini"));
        let signed_out = runtime(CliState::SignedOut {
            executable: PathBuf::from("/usr/local/bin/agy"),
            version: None,
        });
        assert!(update_probe_cache(&mut cache, "gemini", None, &signed_out));
        assert!(!cache.agents.contains_key("gemini"));
        for gone in [
            CliState::Missing,
            CliState::Failed("no".into()),
            CliState::NoGitBash,
        ] {
            assert!(update_probe_cache(&mut cache, "gemini", None, &ready));
            assert!(update_probe_cache(
                &mut cache,
                "gemini",
                None,
                &runtime(gone)
            ));
            assert!(cache.agents.is_empty());
        }
        // Nothing cached: nothing to write.
        assert!(!update_probe_cache(
            &mut cache,
            "gemini",
            None,
            &runtime(CliState::Missing)
        ));
    }

    #[test]
    fn long_titles_shorten_in_the_middle() {
        assert_eq!(shorten("fix tests", 24), "fix tests");
        let long = "Fix the failing lexer tests in the parser crate";
        let short = shorten(long, 24);
        assert_eq!(short.chars().count(), 24);
        assert!(short.starts_with("Fix the fail"));
        assert!(short.ends_with("arser crate"));
    }

    #[test]
    fn mentions_name_the_lines() {
        assert_eq!(mention("src/main.rs", None), "@src/main.rs");
        assert_eq!(mention("src/main.rs", Some((12, 12))), "@src/main.rs#L12");
        assert_eq!(
            mention("src/main.rs", Some((12, 20))),
            "@src/main.rs#L12-20"
        );
    }

    #[test]
    fn limit_levels_and_percents() {
        assert_eq!(limit_level(0.12), LimitLevel::Normal);
        assert_eq!(limit_level(0.8), LimitLevel::Warning);
        assert_eq!(limit_level(0.95), LimitLevel::Critical);
        assert_eq!(percent(0.494), 49);
        assert_eq!(percent(1.3), 100);
    }

    #[test]
    fn resets_read_in_minutes_hours_days() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let at = |seconds| now + Duration::from_secs(seconds);
        assert_eq!(resets_in(at(30), now), "in 1 min");
        assert_eq!(resets_in(at(42 * 60), now), "in 42 min");
        assert_eq!(resets_in(at(3 * 3600), now), "in 3 h");
        assert_eq!(resets_in(at(3 * 3600 + 12 * 60), now), "in 3 h 12 min");
        assert_eq!(resets_in(at(4 * 86400 - 3600), now), "in 4 days");
        assert_eq!(resets_in(now - Duration::from_secs(5), now), "in 1 min");
    }

    #[test]
    fn powershell_command_lines() {
        assert_eq!(
            terminal_command_for(
                r"C:\Users\me\.local\bin\claude.exe",
                &["auth", "login"],
                true
            ),
            r"& C:\Users\me\.local\bin\claude.exe auth login"
        );
        assert_eq!(
            terminal_command_for(r"C:\My Tools\claude.cmd", &["--resume", "a1"], true),
            r"& 'C:\My Tools\claude.cmd' --resume a1"
        );
        assert_eq!(powershell_quote("it's"), "'it''s'");
        // macOS keeps its POSIX quoting.
        assert_eq!(
            terminal_command_for("/Users/me/My Tools/claude", &["auth", "login"], false),
            "'/Users/me/My Tools/claude' auth login"
        );
    }

    #[test]
    fn shell_quoting() {
        assert_eq!(
            shell_quote("/opt/homebrew/bin/claude"),
            "/opt/homebrew/bin/claude"
        );
        assert_eq!(
            shell_quote("/Users/me/My Tools/claude"),
            "'/Users/me/My Tools/claude'"
        );
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
        let call = if cfg!(windows) { "& " } else { "" };
        assert_eq!(
            format_terminal_command(&TerminalCommand {
                program: PathBuf::from("/opt/homebrew/bin/claude"),
                args: vec!["--resume".into(), "3615c7de-b3bc".into()],
                env: Vec::new(),
            }),
            format!("{call}/opt/homebrew/bin/claude --resume 3615c7de-b3bc")
        );
        assert_eq!(
            format_terminal_command(&TerminalCommand {
                program: PathBuf::from("/opt/homebrew/bin/claude"),
                args: Vec::new(),
                env: Vec::new(),
            }),
            format!("{call}/opt/homebrew/bin/claude")
        );
    }
}
