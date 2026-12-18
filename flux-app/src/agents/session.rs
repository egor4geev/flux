//! One coding-agent conversation of the window: an [`flux_agent::AgentConnection`] driven by an
//! [`flux_agent::AgentFactory`] and the shared session model ([`flux_agent::Session`]). The chat
//! reads the model and calls the methods here; what changed comes out as [`SessionEvent`]s.
//!
//! The backend starts with the session (or when a resumed tab comes into sight / the user writes)
//! and restarts with `resume = true` when the user writes after it exited. Every blocking request
//! of the agent (permissions, edits, questions, plan approval) waits for the user; Flux MCP tools
//! wait for the window ([`SessionEvent::ToolCall`] -> [`ClaudeSession::answer_tool`]); post-edit
//! LSP diagnostics wait for [`SessionEvent::EditHook`] -> [`ClaudeSession::answer_edit_hook`].
//!
//! `!` commands ([`ClaudeSession::run_shell`]) run in the project's root through the user's shell
//! with the login shell's environment; when one ends and the agent is idle, its output is handed
//! to the agent (as quiet context when `Capabilities::shell_context_without_turn` is true).
//!
//! Country guard ([`crate::base::region_guard`]): nothing starts or sends unless the country check
//! allows it; a block kills the backend process at once and returns unsent messages via
//! [`SessionEvent::Unsent`].

use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use flux_agent::shell::{self, ShellCommand, ShellEvent};
use flux_agent::{
    AgentConnection, AgentEvent, AgentFactory, AgentId, Answer, Capabilities, Change, EntryId,
    EntryKind, ModeRole, Notice, Pending, PendingKind, Session, SessionStartOptions, ShellState,
    Status, ToolOutput, ToolState, UserInput, find_mode_by_role,
};
use flux_plugin::api::tools::{ConfirmChoice, Confirmation, ToolImage, ToolOutput as PluginOutput};
use futures::StreamExt;
use gpui::{
    App, AppContext, AsyncApp, Context, EventEmitter, SharedString, Subscription, Task, WeakEntity,
};
use serde_json::Value;

use crate::base::region_guard::{self, Gate, Refusal, RegionEvent};
use crate::i18n::tr;
use crate::plugins::tools::{CallEnd, FlowToolFilter, SessionTools};
use crate::plugins::{PluginStore, PluginStoreEvent};

/// How long an edit hook waits for the window's language servers before answering without
/// diagnostics (the agent blocks on the hook until answered).
const EDIT_HOOK_WAIT: Duration = Duration::from_secs(4);
/// While a `!` command runs, the chat is redrawn this often (its clock).
const SHELL_TICK: Duration = Duration::from_secs(1);
/// Maximum bytes kept per `!` command stream for the agent before middle-truncating.
const SHELL_KEEP: usize = 1 << 20;

/// What changed in the session.
#[derive(Debug, Clone, PartialEq)]
pub enum SessionEvent {
    /// The conversation or the session's state changed: redraw.
    Changed,
    /// Idle, working, waiting for the user: the tab's dot, the launchpad, the status bar.
    Status,
    /// A question for the user arrived (by request id): a card; an edit — maybe a diff tab; a
    /// notification when the chat isn't in sight.
    PendingAdded(String),
    /// The question went (answered here or in a diff tab, withdrawn by the agent).
    PendingRemoved(String),
    /// A turn ended.
    TurnFinished {
        is_error: bool,
    },
    /// Nothing runs any more.
    Idle,
    /// The agent changed these files on disk: open documents reload.
    FilesChanged(Vec<PathBuf>),
    Title,
    Limits,
    /// The backend process ended.
    Exited,
    /// The agent called a Flux MCP tool: the window runs it and answers with
    /// [`ClaudeSession::answer_tool`] under `request`.
    ToolCall {
        request: String,
        tool: String,
        input: Value,
    },
    /// An edit ran on this file: the window tells the agent what language servers now find wrong
    /// in it, or nothing ([`ClaudeSession::answer_edit_hook`] under `request`).
    EditHook {
        request: String,
        path: PathBuf,
    },
    /// Messages that didn't go because the country check blocked the agent. The chat puts them
    /// back into its field.
    Unsent(Vec<UserInput>),
    /// The agent listed its models or slash commands (its process started, its commands changed):
    /// the store keeps them for the agent's next drafts.
    Catalog,
}

/// Where an edited message goes back to: the conversation from `from` onward is dropped, and the
/// backend continues at `resume_at` (the message's parent) or starts fresh when `None`.
#[derive(Debug, Clone, PartialEq)]
pub struct EditPoint {
    pub from: EntryId,
    pub resume_at: Option<String>,
}

/// A restart waiting for the old backend process to end before starting at `resume_at`.
struct Restart {
    resume_at: Option<String>,
    input: UserInput,
}

/// Flux-side title ownership for a session.
///
/// Agents with `Capabilities::rename_session == false` (such as Gemini over ACP) cannot persist
/// custom session titles in their own storage, so Flux keeps `custom` locally and saves it to
/// `agent-titles.json` once a session id exists. Agents with native `rename_session` (Claude Code)
/// queue `pending_native` when renamed while disconnected (e.g. a draft before its first message)
/// and flush it once the backend reports `Ready`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct TitleState {
    custom: Option<String>,
    pending_native: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RenameAction {
    Ignore,
    SendNative(String),
    QueueNative {
        title: String,
        start_backend: bool,
    },
    ApplyCustom {
        title: String,
        persist_id: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ReadyTitleAction {
    None,
    SendNative(String),
    PersistCustom { id: String, title: String },
}

impl TitleState {
    fn with_custom(title: String) -> Self {
        Self {
            custom: Some(title),
            pending_native: None,
        }
    }

    fn custom_title(&self) -> Option<&str> {
        self.custom.as_deref()
    }

    fn set_custom(&mut self, title: String) {
        self.pending_native = None;
        self.custom = Some(title);
    }

    fn plan_rename(
        &mut self,
        raw: &str,
        native_rename: bool,
        has_connection: bool,
        is_draft: bool,
        cli_id: Option<&str>,
    ) -> RenameAction {
        let title = raw.trim().to_string();
        if title.is_empty() {
            return RenameAction::Ignore;
        }
        if native_rename {
            if has_connection {
                self.pending_native = None;
                return RenameAction::SendNative(title);
            }
            self.pending_native = Some(title.clone());
            return RenameAction::QueueNative {
                title,
                start_backend: !is_draft && cli_id.is_some(),
            };
        }
        self.custom = Some(title.clone());
        self.pending_native = None;
        RenameAction::ApplyCustom {
            title,
            persist_id: cli_id.map(str::to_string),
        }
    }

    fn should_ignore_agent_title(&self, native_rename: bool) -> bool {
        if native_rename {
            self.pending_native.is_some()
        } else {
            self.custom.is_some()
        }
    }

    fn on_ready(&mut self, native_rename: bool, session_id: Option<&str>) -> ReadyTitleAction {
        if let Some(title) = self.pending_native.take() {
            return ReadyTitleAction::SendNative(title);
        }
        if !native_rename && let (Some(id), Some(title)) = (session_id, self.custom.clone()) {
            return ReadyTitleAction::PersistCustom {
                id: id.to_string(),
                title,
            };
        }
        ReadyTitleAction::None
    }

    fn switch_agent(&mut self, next_native_rename: bool) -> Option<String> {
        let kept = self.custom.take().or_else(|| self.pending_native.take())?;
        if next_native_rename {
            self.pending_native = Some(kept.clone());
        } else {
            self.custom = Some(kept.clone());
        }
        Some(kept)
    }
}

/// Who owns this [`ClaudeSession`]: an interactive user tab or an automated `flux-flow` run.
#[derive(Clone, Debug, Default)]
pub(crate) enum SessionOrigin {
    #[default]
    User,
    Flow(FlowSessionPolicy),
}

/// Hardening rules enforced directly inside [`ClaudeSession`] for automated flow turns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FlowSessionPolicy {
    pub read_only: bool,
    pub tainted: bool,
    pub allow_workspace_tools: bool,
    pub origin_plugin_id: Option<String>,
    pub origin_target: Option<String>,
    /// Isolated git worktree root when running in `WorktreeCode` mode (`!read_only`).
    pub worktree_root: Option<PathBuf>,
    pub allow_git_push: bool,
    pub protected_branches: Vec<String>,
    /// The targets the flow binds, by plugin (API 0.9): the grants of the session's plugin tool
    /// calls. None for the builder and the history view.
    pub grants: std::collections::BTreeMap<String, Vec<String>>,
    /// A private step's session (API 0.9): nothing of it is kept on disk.
    pub private: bool,
}

impl FlowSessionPolicy {
    fn tool_filter(&self) -> FlowToolFilter {
        FlowToolFilter {
            allow_write_tools: false,
            pinned_origin: if self.tainted {
                self.origin_plugin_id
                    .clone()
                    .zip(self.origin_target.clone())
            } else {
                None
            },
            grants: self.grants.clone(),
            private: self.private,
        }
    }

    /// Computes CLI-level built-in tool restrictions (`--tools` and `--disallowedTools`) enforced
    /// on the spawned agent process so user settings (e.g. pre-allowed Bash/Read/WebFetch in
    /// `~/.claude/settings.json`) can never bypass read-only or foreign-text taint isolation.
    pub(crate) fn cli_tool_restrictions(&self) -> (Option<Vec<String>>, Vec<String>) {
        let mut disallowed: Vec<String> = [
            "WebFetch",
            "WebSearch",
            "ExitPlanMode",
            "AskUserQuestion",
            "TodoWrite",
            "Agent",
            "Task",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        if !self.read_only && self.worktree_root.is_some() {
            // Isolated worktree code mode: allow local file tools inside the worktree; NEVER allow
            // `Bash` when the run is tainted by foreign text (prevents shell exfiltration & escapes
            // outside the worktree while still letting the agent edit code cleanly).
            let mut allowed = vec![
                "Read".into(),
                "Grep".into(),
                "Glob".into(),
                "LS".into(),
                "Edit".into(),
                "Write".into(),
                "MultiEdit".into(),
                "NotebookEdit".into(),
            ];
            if self.tainted {
                disallowed.push("Bash".into());
            } else {
                allowed.push("Bash".into());
            }
            return (Some(allowed), disallowed);
        }
        disallowed.extend(
            ["Bash", "Edit", "Write", "MultiEdit", "NotebookEdit"]
                .into_iter()
                .map(str::to_string),
        );
        if self.tainted {
            disallowed.extend(
                ["Read", "Grep", "Glob", "LS", "NotebookRead"]
                    .into_iter()
                    .map(str::to_string),
            );
            // Disable all built-in tools; only pinned read-only MCP plugin tools remain available.
            (Some(Vec::new()), disallowed)
        } else {
            (
                Some(vec!["Read".into(), "Grep".into(), "Glob".into()]),
                disallowed,
            )
        }
    }
}

pub struct ClaudeSession {
    factory: Arc<dyn AgentFactory>,
    origin: SessionOrigin,
    /// Set whenever the current automated flow turn invokes a foreign-text tool or web fetch.
    turn_read_foreign_text: bool,
    model: Session,
    options: SessionStartOptions,
    connection: Option<Box<dyn AgentConnection>>,
    _pump: Option<Task<()>>,
    /// The tools of the window's plugins (API 0.5): those the server lists, their calls, how
    /// their steps look.
    plugin_tools: SessionTools,
    /// A plugin that stops ends its calls.
    _plugin_events: Option<Subscription>,
    /// Whether the conversation is in memory, on disk only, or being read.
    history: History,
    _load: Option<Task<()>>,
    /// `!` commands, running or ended and not handed to the agent yet.
    shells: HashMap<EntryId, ShellRun>,
    /// Ended `!` commands whose records wait for the agent to be idle, in the order they ended.
    held: Vec<EntryId>,
    /// Redraws the chat each second while a `!` command runs.
    shell_ticker: Option<Task<()>>,
    /// An edited message waits for the old process to end; its remaining events are ignored.
    restart: Option<Restart>,
    /// What the message field starts with (a plugin's session with its context).
    draft: Option<SessionDraft>,
    /// A redraw of the conversation waits for the next animation tick ([`Self::emit`]).
    redraw_pending: bool,
    /// What waits for the country check.
    region_wait: RegionWait,
    /// A block of the country check kills the backend process.
    _region: Option<Subscription>,
    /// The agent's own default model (e.g. `currentModelId` from `session/new`), cached from a
    /// fresh session for drafts when Settings → Agents leaves the model on default.
    default_model: Option<String>,
    /// Flux-side title ownership (custom titles for agents without native rename, pending renames
    /// queued before handshake).
    titles: TitleState,
    /// A workflow builder chat (`flows::view::builder_chat`): sandboxed like a flow session, but
    /// the user writes into it.
    builder: bool,
    /// Context the agent reads in front of the user's next message, never shown in the chat
    /// (the builder: the workflow as the canvas has it now, when the user changed it).
    hidden_context: Option<HiddenContext>,
    /// A flow step's saved conversation, only to be read ([`Self::flow_history`]): its backend
    /// never starts.
    history_only: bool,
    /// The saved conversation couldn't be read (gone, or never written).
    history_failed: bool,
    /// A chat drew the conversation since its last read began ([`Self::note_drawn`]): a read for
    /// the commit panel's lists doesn't let a chat on screen go ([`Self::read_for_lists`]).
    drawn: Cell<bool>,
}

/// Gives the text the agent reads in front of the user's message, or nothing.
pub(crate) type HiddenContext = std::rc::Rc<dyn Fn(&App) -> Option<String>>;

/// What waits for an answer of the country check: the process's start and the messages, which go
/// in their order once it allows.
#[derive(Default)]
struct RegionWait {
    waiting: bool,
    start: bool,
    inputs: Vec<UserInput>,
}

/// A chat out of sight this long, its agent idle and waiting for nothing, lets its conversation
/// go from memory ([`ClaudeSession::unload`]).
pub(crate) const UNLOAD_AFTER: Duration = Duration::from_secs(30 * 60);

/// [`UNLOAD_AFTER`], or seconds from `FLUX_CHAT_UNLOAD_SECS` in a scenario build.
pub(crate) fn unload_after() -> Duration {
    #[cfg(feature = "scenario")]
    if let Some(secs) = std::env::var("FLUX_CHAT_UNLOAD_SECS")
        .ok()
        .and_then(|secs| secs.trim().parse::<u64>().ok())
    {
        return Duration::from_secs(secs);
    }
    UNLOAD_AFTER
}

/// Where a saved session's conversation is (release 0.9.0, «lazy chats»): a chat restored at
/// start reads its transcript only when first shown, and one out of sight for long lets it go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HistoryState {
    /// In memory (or there is nothing saved to read: a new session).
    InMemory,
    /// On disk only: read when the chat is shown or something needs the conversation.
    OnDisk,
    /// Being read.
    Reading,
}

/// The conversation's place and what waits for it to be read.
struct History {
    state: HistoryState,
    /// Times the transcript was read: the remote hub takes what came with a new read as known.
    loads: u32,
    /// The backend starts once the conversation is read (its new turn goes after the old ones).
    start: bool,
    /// Messages sent meanwhile, with the text the agent reads instead (when given).
    inputs: Vec<(UserInput, Option<String>)>,
    waiters: Vec<futures::channel::oneshot::Sender<()>>,
}

impl History {
    fn new(state: HistoryState) -> Self {
        Self {
            state,
            loads: 0,
            start: false,
            inputs: Vec::new(),
            waiters: Vec::new(),
        }
    }

    /// On disk → reading: whether a read starts now.
    fn begin_read(&mut self) -> bool {
        let begin = self.state == HistoryState::OnDisk;
        if begin {
            self.state = HistoryState::Reading;
        }
        begin
    }

    /// The read ended (well or not): in memory; what waited for it is handed back.
    fn finish_read(&mut self) -> AfterRead {
        self.state = HistoryState::InMemory;
        self.loads += 1;
        AfterRead {
            start: std::mem::take(&mut self.start),
            inputs: std::mem::take(&mut self.inputs),
            waiters: std::mem::take(&mut self.waiters),
        }
    }

    /// Something waits for the read.
    fn has_waiting(&self) -> bool {
        self.start || !self.inputs.is_empty()
    }
}

/// What waited for a read of the conversation.
struct AfterRead {
    start: bool,
    inputs: Vec<(UserInput, Option<String>)>,
    waiters: Vec<futures::channel::oneshot::Sender<()>>,
}

/// What decides whether a session may let its conversation go ([`may_unload`]).
#[derive(Clone, Copy, Debug, Default)]
struct UnloadFacts {
    in_memory: bool,
    read_failed: bool,
    /// The conversation is saved by the agent (a session id to read it back by).
    saved: bool,
    /// An automation's session, a builder's chat, a flow step's history, a draft.
    special: bool,
    /// Idle, or stopped cleanly.
    idle: bool,
    pending: bool,
    background: bool,
    /// `!` commands running or waiting to be handed over, an edited message restarting, messages
    /// waiting for the country check or for a read.
    busy: bool,
}

/// A conversation goes from memory only when reading it back loses nothing a restart wouldn't:
/// nothing runs, nothing asks, nothing waits, and the agent saved it.
fn may_unload(facts: UnloadFacts) -> bool {
    facts.in_memory
        && !facts.read_failed
        && facts.saved
        && !facts.special
        && facts.idle
        && !facts.pending
        && !facts.background
        && !facts.busy
}

/// The start of a session's message field: text, and attachments as chips (part 10.3).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionDraft {
    pub prompt: Option<String>,
    pub attachments: Vec<Attachment>,
}

/// Something that goes along with a message (part 10.3): a chip in the field with its label, its
/// Markdown in the message ([`attachments_text`]) — a plugin's task, say.
#[derive(Clone, Debug, PartialEq)]
pub struct Attachment {
    pub label: String,
    pub markdown: String,
}

/// The attachments as the agent reads them, before the message: each in a tag named by its label.
pub fn attachments_text(attachments: &[Attachment]) -> String {
    attachments
        .iter()
        .map(|attachment| {
            format!(
                "<attachment name=\"{}\">\n{}\n</attachment>",
                attachment.label.replace('"', "'"),
                attachment.markdown.trim()
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// A message with its attachments in front.
pub fn with_attachments(attachments: &[Attachment], message: &str) -> String {
    let attachments = attachments_text(attachments);
    match (attachments.is_empty(), message.trim().is_empty()) {
        (true, _) => message.to_string(),
        (false, true) => attachments,
        (false, false) => format!("{attachments}\n\n{message}"),
    }
}

/// A `!` command: its process and what it printed, for the agent.
struct ShellRun {
    command: String,
    process: Option<ShellCommand>,
    stdout: String,
    stderr: String,
    exit_code: Option<i32>,
    stopped: bool,
    ended: bool,
    answer: bool,
    _pump: Option<Task<()>>,
}

impl EventEmitter<SessionEvent> for ClaudeSession {}

impl ClaudeSession {
    /// Creates a new draft session via `factory` without spawning the agent process yet.
    /// The backend starts lazily on the first message ([`Self::send`]) so empty tabs do not
    /// create persisted conversations on disk (important for ACP / `agy`).
    pub fn new(
        factory: Arc<dyn AgentFactory>,
        mut options: SessionStartOptions,
        plugins: Option<WeakEntity<PluginStore>>,
        cx: &mut Context<Self>,
    ) -> Self {
        if !options.resume && options.session_id.is_none() {
            options.session_id = factory.new_session_id();
        }
        let mut session = Self::idle(factory, options, plugins, true);
        session.watch_region(cx);
        session.watch_plugins(cx);
        session
    }

    /// Creates an automated flow session (`SessionOrigin::Flow`) with enforced read-only /
    /// taint-pinning guards. Works with or without a window `PluginStore`.
    pub(crate) fn new_flow(
        factory: Arc<dyn AgentFactory>,
        mut options: SessionStartOptions,
        plugins: Option<WeakEntity<PluginStore>>,
        policy: FlowSessionPolicy,
        cx: &mut Context<Self>,
    ) -> Self {
        if !options.resume && options.session_id.is_none() {
            options.session_id = factory.new_session_id();
        }
        let resumed = options.resume;
        let mut session = Self::idle(factory, options, plugins, !resumed);
        session
            .plugin_tools
            .set_flow_filter(Some(policy.tool_filter()));
        session.origin = SessionOrigin::Flow(policy);
        if resumed {
            session.model.info.session_id = session.options.session_id.clone();
            session.model.status = Status::Idle;
        }
        session.watch_region(cx);
        session.watch_plugins(cx);
        session
    }

    pub(crate) fn is_flow(&self) -> bool {
        matches!(self.origin, SessionOrigin::Flow(_))
    }

    /// Whether this session is ephemeral or belongs to a private automation step: its content and
    /// images must never be forwarded to remote watchers.
    pub(crate) fn is_private(&self) -> bool {
        self.options.ephemeral
            || matches!(&self.origin, SessionOrigin::Flow(policy) if policy.private)
    }

    /// An automation's session the user only looks at: no message field, no process started
    /// by showing it (a builder chat is the user's own).
    pub(crate) fn is_flow_view_only(&self) -> bool {
        self.is_flow() && !self.builder
    }

    /// A flow step's conversation read from the agent's own history (its session gone from
    /// memory): read-only like a flow session, and its backend never starts — nothing resumes.
    pub(crate) fn flow_history(
        factory: Arc<dyn AgentFactory>,
        options: SessionStartOptions,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut session = Self::resumed(factory, options, None, cx);
        session.ensure_loaded(cx);
        session.origin = SessionOrigin::Flow(FlowSessionPolicy {
            private: false,
            grants: Default::default(),
            read_only: true,
            tainted: false,
            allow_workspace_tools: false,
            origin_plugin_id: None,
            origin_target: None,
            worktree_root: None,
            allow_git_push: false,
            protected_branches: Vec::new(),
        });
        session.history_only = true;
        session
    }

    /// The conversation is a flow step's history that couldn't be read.
    pub(crate) fn history_failed(&self) -> bool {
        self.history_failed
    }

    /// A workflow builder chat: a flow session's sandbox (`policy`), and the user writes into
    /// it; `hidden_context` goes to the agent in front of each message when it has something.
    pub(crate) fn new_builder(
        factory: Arc<dyn AgentFactory>,
        options: SessionStartOptions,
        plugins: Option<WeakEntity<PluginStore>>,
        policy: FlowSessionPolicy,
        hidden_context: HiddenContext,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut session = Self::new_flow(factory, options, plugins, policy, cx);
        session.builder = true;
        session.hidden_context = Some(hidden_context);
        session
    }

    /// Sends `input` as the chat shows it while the agent reads `agent_text` (a builder's
    /// automatic report of what was wrong with its workflow). Builder chats only.
    pub(crate) fn send_as(&mut self, input: UserInput, agent_text: String, cx: &mut Context<Self>) {
        if self.builder {
            self.send_inner_as(input, Some(agent_text), cx);
        }
    }

    /// A line of Flux in the conversation (the builder: the workflow applied, or why not).
    pub(crate) fn push_flux_note(&mut self, text: String, warning: bool, cx: &mut Context<Self>) {
        let changes = self.model.push_notice(Notice::Info {
            level: if warning { "warning" } else { "info" }.into(),
            text,
        });
        self.emit(changes, cx);
    }

    pub(crate) fn reset_flow_turn_telemetry(&mut self) {
        self.turn_read_foreign_text = false;
    }

    pub(crate) fn flow_turn_read_foreign_text(&self) -> bool {
        self.turn_read_foreign_text
    }

    pub(crate) fn update_flow_policy(&mut self, policy: FlowSessionPolicy) {
        self.plugin_tools
            .set_flow_filter(Some(policy.tool_filter()));
        self.origin = SessionOrigin::Flow(policy);
    }

    /// Returns `true` only if this live flow session matches `cwd`, `mode_id`, and CLI-level
    /// tool/taint restrictions so reusing it can never weaken sandboxing or bypass MCP filters.
    pub(crate) fn can_reuse_for_flow(
        &self,
        cwd: &std::path::Path,
        mode_id: &str,
        next: &FlowSessionPolicy,
    ) -> bool {
        let SessionOrigin::Flow(current) = &self.origin else {
            return false;
        };
        if self.model.info.cwd != cwd || self.options.mode.as_deref() != Some(mode_id) {
            return false;
        }
        if self.connection.is_some()
            && (current.read_only != next.read_only
                || (!current.tainted && next.tainted)
                || current.origin_plugin_id != next.origin_plugin_id
                || current.origin_target != next.origin_target
                || current.worktree_root != next.worktree_root
                || current.allow_git_push != next.allow_git_push
                || current.protected_branches != next.protected_branches)
        {
            return false;
        }
        true
    }

    pub(crate) fn end_service_plugin_calls(&mut self, plugin: &str, cx: &mut Context<Self>) {
        self.end_plugin_calls(Some(plugin), CallEnd::PluginStopped, cx);
    }

    /// Reopens a saved session without spawning a backend process until its chat is shown
    /// ([`Self::ensure_started`]) or the user writes. Its transcript isn't read yet either
    /// ([`Self::ensure_loaded`]): only its title is known.
    pub fn resumed(
        factory: Arc<dyn AgentFactory>,
        options: SessionStartOptions,
        plugins: Option<WeakEntity<PluginStore>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut session = Self::idle(factory.clone(), options, plugins, false);
        session.watch_region(cx);
        session.watch_plugins(cx);
        session.model.info.session_id = session.options.session_id.clone();
        if let Some(id) = session.options.session_id.as_deref()
            && let Some(title) =
                crate::agents::history::load_session_title(session.agent_id().as_str(), id)
        {
            session.titles = TitleState::with_custom(title.clone());
            session.model.info.title = Some(title);
        }
        session.model.status = Status::Idle;
        // Read when the chat is first shown or something needs the conversation.
        session.history = History::new(HistoryState::OnDisk);
        session
    }

    fn idle(
        factory: Arc<dyn AgentFactory>,
        options: SessionStartOptions,
        plugins: Option<WeakEntity<PluginStore>>,
        draft: bool,
    ) -> Self {
        let mut model = if draft {
            Session::draft(factory.descriptor().id.clone(), options.cwd.clone())
        } else {
            Session::new(factory.descriptor().id.clone(), options.cwd.clone())
        };
        model.info.available_modes = factory.default_modes();
        model.info.available_efforts = factory.default_efforts();
        if let Some(model_id) = options
            .model
            .as_ref()
            .or(options.settings.model.as_ref())
            .cloned()
        {
            model.info.model = Some(model_id);
        }
        if let Some(mode) = options
            .mode
            .as_ref()
            .or(options.settings.mode.as_ref())
            .cloned()
        {
            model.info.mode = mode;
        }
        if let Some(effort) = options
            .effort
            .as_ref()
            .or(options.settings.effort.as_ref())
            .cloned()
        {
            model.info.effort = Some(effort);
        }
        Self {
            factory,
            origin: SessionOrigin::User,
            turn_read_foreign_text: false,
            model,
            options,
            connection: None,
            _pump: None,
            plugin_tools: SessionTools::new(plugins),
            _plugin_events: None,
            history: History::new(HistoryState::InMemory),
            _load: None,
            shells: HashMap::new(),
            held: Vec::new(),
            shell_ticker: None,
            restart: None,
            draft: None,
            redraw_pending: false,
            region_wait: RegionWait::default(),
            _region: None,
            default_model: None,
            titles: TitleState::default(),
            builder: false,
            hidden_context: None,
            history_only: false,
            history_failed: false,
            drawn: Cell::new(false),
        }
    }

    pub fn factory(&self) -> &Arc<dyn AgentFactory> {
        &self.factory
    }

    pub fn descriptor(&self) -> &flux_agent::AgentDescriptor {
        self.factory.descriptor()
    }

    pub fn capabilities(&self) -> &Capabilities {
        self.factory.capabilities()
    }

    pub fn agent_id(&self) -> &AgentId {
        &self.factory.descriptor().id
    }

    /// The agent's process id while the session runs one (the memory report).
    pub fn pid(&self) -> Option<u32> {
        self.connection
            .as_ref()
            .and_then(|connection| connection.pid())
    }

    /// The agent's remembered default model for drafts when Settings → Agents leaves the model
    /// on default.
    pub fn default_model(&self) -> Option<&str> {
        self.default_model.as_deref()
    }

    /// True while this session is still a pre-start draft (no process spawned, no messages sent).
    pub fn is_draft(&self) -> bool {
        self.model.status == Status::Draft
            && self.connection.is_none()
            && self.model.entries.is_empty()
    }

    /// Pre-populates available models, modes, and efforts probed from the agent CLI before a draft
    /// session starts.
    pub fn set_initial_probe(
        &mut self,
        models: Vec<flux_agent::ModelOption>,
        modes: Vec<flux_agent::ModeOption>,
        efforts: Vec<flux_agent::EffortOption>,
    ) {
        if self.model.models.is_empty() && !models.is_empty() {
            self.model.models = models;
        }
        if !modes.is_empty() {
            self.model.info.available_modes = modes;
        }
        if !efforts.is_empty() {
            self.model.info.available_efforts = efforts;
        }
    }

    /// What the agent offers before the process starts: the models, slash commands and default
    /// model of a draft's pickers and `/` menu (empty lists and `None` keep what the draft has).
    /// The process's own lists replace them once it starts.
    pub fn set_catalog(
        &mut self,
        models: Vec<flux_agent::ModelOption>,
        commands: Vec<flux_agent::SlashCommand>,
        default_model: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if !self.is_draft() {
            return;
        }
        let mut changed = false;
        if !models.is_empty() && self.model.models != models {
            self.model.models = models;
            changed = true;
        }
        if !commands.is_empty() && self.model.commands != commands {
            self.model.commands = commands;
            changed = true;
        }
        if default_model.is_some() && self.default_model != default_model {
            self.default_model = default_model;
            changed = true;
        }
        if changed {
            cx.emit(SessionEvent::Changed);
            cx.notify();
        }
    }

    /// Switches a draft session (before its first message) to another registered agent factory.
    /// Returns `false` if the session has already started.
    pub fn switch_agent(
        &mut self,
        factory: Arc<dyn AgentFactory>,
        mut options: SessionStartOptions,
        probed_models: Vec<flux_agent::ModelOption>,
        probed_modes: Vec<flux_agent::ModeOption>,
        probed_efforts: Vec<flux_agent::EffortOption>,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.is_draft() {
            return false;
        }
        if !options.resume && options.session_id.is_none() {
            options.session_id = factory.new_session_id();
        }
        let mut model = Session::draft(factory.descriptor().id.clone(), options.cwd.clone());
        model.info.available_modes = if probed_modes.is_empty() {
            factory.default_modes()
        } else {
            probed_modes
        };
        model.info.available_efforts = if probed_efforts.is_empty() {
            factory.default_efforts()
        } else {
            probed_efforts
        };
        model.models = probed_models;
        model.info.model = options
            .model
            .as_ref()
            .or(options.settings.model.as_ref())
            .cloned();
        if let Some(mode) = options
            .mode
            .as_ref()
            .or(options.settings.mode.as_ref())
            .cloned()
        {
            model.info.mode = mode;
        }
        model.info.effort = options
            .effort
            .as_ref()
            .or(options.settings.effort.as_ref())
            .cloned();
        let next_native_rename = factory.capabilities().rename_session;
        if let Some(title) = self.titles.switch_agent(next_native_rename) {
            model.info.title = Some(title);
        }
        self.factory = factory;
        self.options = options;
        self.model = model;
        self.default_model = None;
        cx.emit(SessionEvent::Status);
        cx.emit(SessionEvent::Changed);
        cx.notify();
        true
    }

    /// Records the LSP diagnostic error count for the most recent finished turn so the chat's
    /// "Done" summary card can display "0 new LSP errors" (or how many errors remain).
    pub fn set_last_turn_lsp_errors(&mut self, count: usize, cx: &mut Context<Self>) {
        if let Some(entry) = self
            .model
            .entries
            .iter_mut()
            .rev()
            .find(|e| matches!(e.kind, EntryKind::TurnEnd(_)))
            && let EntryKind::TurnEnd(summary) = &mut entry.kind
        {
            summary.new_lsp_errors = Some(count);
            cx.emit(SessionEvent::Changed);
            cx.notify();
        }
    }

    /// What the chat's field starts with (part 10.3), set before the chat is made.
    pub fn set_draft(&mut self, draft: SessionDraft) {
        self.draft = Some(draft);
    }

    /// The field's start, once: the chat's field takes it.
    pub fn take_draft(&mut self) -> Option<SessionDraft> {
        self.draft.take()
    }

    /// Reads the saved conversation when it is only on disk (a restored chat coming into sight,
    /// a message to it, a remote call that needs it); nothing when it is in memory or being read.
    pub fn ensure_loaded(&mut self, cx: &mut Context<Self>) {
        if !self.history.begin_read() {
            return;
        }
        self.drawn.set(false);
        let factory = self.factory.clone();
        let cwd = self.options.cwd.clone();
        let settings = self.options.settings.clone();
        let session_id = self.cli_id().unwrap_or_default().to_string();
        let read = cx.background_spawn(async move {
            factory
                .load_session(&settings, &cwd, &session_id)
                .map_err(|err| (session_id, err.to_string()))
        });
        #[cfg(feature = "scenario")]
        let since = std::time::Instant::now();
        self._load = Some(cx.spawn(async move |this, cx| {
            let loaded = read.await;
            this.update(cx, |this, cx| {
                this.loaded(loaded, cx);
                #[cfg(feature = "scenario")]
                eprintln!(
                    "flux: scenario: chat {} read in {} ms ({} entries)",
                    this.cli_id().unwrap_or_default(),
                    since.elapsed().as_millis(),
                    this.model.entries.len()
                );
            })
            .ok();
        }));
        cx.emit(SessionEvent::Changed);
        cx.notify();
    }

    /// Resolves once the conversation is in memory (read now when it is only on disk); at once
    /// when it already is. Dropped with the session.
    pub fn when_loaded(
        &mut self,
        cx: &mut Context<Self>,
    ) -> futures::channel::oneshot::Receiver<()> {
        let (tx, rx) = futures::channel::oneshot::channel();
        if self.history.state == HistoryState::InMemory {
            let _ = tx.send(());
        } else {
            self.history.waiters.push(tx);
            self.ensure_loaded(cx);
        }
        rx
    }

    fn loaded(&mut self, loaded: Result<Session, (String, String)>, cx: &mut Context<Self>) {
        self._load = None;
        let reread = self.history.loads > 0;
        let after = self.history.finish_read();
        match loaded {
            Ok(mut saved) => {
                // Read again after being let go: the changed files stayed in memory as the commit
                // panel left them (those it forgot don't come back).
                if reread {
                    saved.changed_files.clear();
                }
                let changes = self.model.prepend_history(saved);
                if let Some(custom) = self.titles.custom_title() {
                    self.model.info.title = Some(custom.to_string());
                }
                self.emit(changes, cx);
            }
            Err((id, err)) => {
                self.history_failed = true;
                eprintln!(
                    "flux: can't read {} session {id}: {err}",
                    self.factory.descriptor().name
                );
                cx.emit(SessionEvent::Changed);
                cx.notify();
            }
        }
        if after.start {
            self.start(cx);
        }
        for (input, agent_text) in after.inputs {
            self.send_inner_as(input, agent_text, cx);
        }
        for waiter in after.waiters {
            let _ = waiter.send(());
        }
    }

    /// Whether the conversation may go from memory now ([`Self::unload`]).
    pub fn can_unload(&self) -> bool {
        let failed_exit = matches!(self.model.status, Status::Exited { code } if code.is_some() && code != Some(0));
        may_unload(UnloadFacts {
            in_memory: self.history.state == HistoryState::InMemory,
            read_failed: self.history_failed,
            saved: self.cli_id().is_some() && !self.is_draft(),
            special: self.is_flow() || self.builder || self.history_only,
            idle: !failed_exit && matches!(self.model.status, Status::Idle | Status::Exited { .. }),
            pending: !self.model.pending.is_empty(),
            background: !self.model.background.is_empty(),
            busy: !self.shells.is_empty()
                || !self.held.is_empty()
                || self.restart.is_some()
                || self.region_wait.waiting
                || !self.region_wait.inputs.is_empty()
                || self.history.has_waiting(),
        })
    }

    /// Lets the conversation go from memory (a chat out of sight for [`UNLOAD_AFTER`]); it is read
    /// from the transcript again when shown. The backend process, if any, stays. Returns whether
    /// it went.
    pub fn unload(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.can_unload() {
            return false;
        }
        let changes = self.model.drop_conversation();
        self.history.state = HistoryState::OnDisk;
        self.emit(changes, cx);
        true
    }

    /// A chat drew the conversation (or its loading state): it is on screen.
    pub fn note_drawn(&self) {
        self.drawn.set(true);
    }

    /// A restored chat never read since the start: its changed files aren't known yet.
    pub fn never_read(&self) -> bool {
        self.history.state == HistoryState::OnDisk && self.history.loads == 0
    }

    /// Reads a restored chat for the commit panel's lists (its changed files), then lets the
    /// conversation go again unless a chat drew it meanwhile: the files stay, the memory doesn't.
    /// Resolves when done.
    pub fn read_for_lists(&mut self, cx: &mut Context<Self>) -> Task<()> {
        let loaded = self.when_loaded(cx);
        cx.spawn(async move |this, cx| {
            if loaded.await.is_err() {
                return;
            }
            this.update(cx, |this, cx| {
                if !this.drawn.get() {
                    this.unload(cx);
                }
            })
            .ok();
        })
    }

    /// Whether the conversation is in memory (not only on disk, not being read).
    pub fn has_history(&self) -> bool {
        self.history.state == HistoryState::InMemory
    }

    /// How many times the transcript was read: a new read renumbers the entries.
    pub fn loads(&self) -> u32 {
        self.history.loads
    }

    /// The title the history knows of a resumed session: shown at once, before loading finishes.
    pub fn set_title_hint(&mut self, title: String) {
        if self.model.info.title.is_none() && !title.trim().is_empty() {
            self.model.info.title = Some(title);
        }
    }

    /// The conversation isn't in memory yet: on disk only, or being read.
    pub fn is_loading(&self) -> bool {
        self.history.state != HistoryState::InMemory
    }

    pub fn is_started(&self) -> bool {
        self.connection.is_some()
    }

    /// Starts the backend of a session that has none (a resumed one coming into sight).
    pub fn ensure_started(&mut self, cx: &mut Context<Self>) {
        if self.connection.is_none() {
            if let Some(id) = self.model.info.session_id.clone() {
                self.options.session_id = Some(id);
                self.options.resume = true;
            }
            self.start(cx);
        }
    }

    /// The window ran a Flux tool the agent called ([`SessionEvent::ToolCall`]).
    pub fn answer_tool(&mut self, request: &str, output: ToolOutput, _cx: &mut Context<Self>) {
        if let Some(conn) = &self.connection {
            let _ = conn.answer_tool(request, output);
        }
    }

    // --- The plugins' tools (API 0.5) ---

    pub(crate) fn plugin_tools(&self) -> &SessionTools {
        &self.plugin_tools
    }

    pub(crate) fn plugin_tool_answered(
        &mut self,
        call: u64,
        output: PluginOutput,
        images: Vec<ToolImage>,
        cx: &mut Context<Self>,
    ) {
        let Some((request, card)) = self.plugin_tools.answered(call, &output) else {
            return;
        };
        if card {
            let changes = self.model.resolve(
                &request,
                &Answer::Allow {
                    remember: Vec::new(),
                },
            );
            self.emit(changes, cx);
        }
        let images = images
            .into_iter()
            .map(|img| flux_agent::ImageAttachment {
                media_type: img.media_type,
                data: img.data.into(),
            })
            .collect();
        let output = ToolOutput {
            text: output.text,
            images,
            is_error: output.error,
        };
        self.answer_tool(&request, output, cx);
        cx.emit(SessionEvent::Changed);
        cx.notify();
    }

    pub(crate) fn show_plugin_card(
        &mut self,
        call: u64,
        card: Confirmation,
        cx: &mut Context<Self>,
    ) {
        let Some(shown) = self.plugin_tools.show_card(call, card) else {
            return;
        };
        if shown.replaced {
            cx.emit(SessionEvent::Changed);
            cx.notify();
            return;
        }
        if let Some(tool) = self.model.tool_mut(&shown.tool_use_id) {
            tool.state = ToolState::Waiting;
        }
        self.model.pending.push(Pending {
            id: shown.request.clone(),
            tool_use_id: shown.tool_use_id,
            tool: shown.tool_name,
            display_name: shown.title,
            description: shown.subtitle,
            input: shown.input,
            kind: PendingKind::Tool,
            suggestions: Vec::new(),
            permission_options: Vec::new(),
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: true,
            from_agent: false,
        });
        self.model.status = Status::WaitingForUser;
        self.emit(
            vec![
                Change::PendingAdded(shown.request),
                Change::Entries,
                Change::Status,
            ],
            cx,
        );
    }

    pub(crate) fn choose_on_card(
        &mut self,
        request: &str,
        choice: ConfirmChoice,
        cx: &mut Context<Self>,
    ) {
        if !self.plugin_tools.choose(request, choice, cx) {
            return;
        }
        let answer = match choice {
            ConfirmChoice::Rejected => Answer::Deny {
                message: String::new(),
                interrupt: false,
            },
            ConfirmChoice::Confirmed | ConfirmChoice::Edit => Answer::Allow {
                remember: Vec::new(),
            },
        };
        let changes = self.model.resolve(request, &answer);
        self.emit(changes, cx);
    }

    fn end_plugin_calls(&mut self, plugin: Option<&str>, end: CallEnd, cx: &mut Context<Self>) {
        let ended = self.plugin_tools.end_calls(plugin, end, cx);
        let mut changes = Vec::new();
        for (request, card) in ended {
            if card {
                changes.extend(self.model.resolve(
                    &request,
                    &Answer::Deny {
                        message: String::new(),
                        interrupt: false,
                    },
                ));
            }
            let error = match end {
                CallEnd::Interrupted => Some("The user interrupted the call.".to_string()),
                CallEnd::PluginStopped => Some(format!(
                    "The plugin {} stopped before it answered.",
                    plugin.unwrap_or("of this tool")
                )),
                CallEnd::Withdrawn => None,
            };
            if let Some(error) = error {
                self.answer_tool(&request, ToolOutput::error(error), cx);
            }
        }
        if !changes.is_empty() {
            self.emit(changes, cx);
        }
    }

    pub(crate) fn end_plugin_calls_on_close(&mut self, cx: &mut Context<Self>) {
        self.end_plugin_calls(None, CallEnd::Withdrawn, cx);
    }

    fn watch_plugins(&mut self, cx: &mut Context<Self>) {
        let Some(store) = self.plugin_tools.store().and_then(WeakEntity::upgrade) else {
            return;
        };
        self._plugin_events = Some(cx.subscribe(&store, |this, _, event, cx| {
            if let PluginStoreEvent::PluginStopped(plugin) = event {
                this.end_plugin_calls(Some(plugin), CallEnd::PluginStopped, cx);
            }
        }));
    }

    /// The window looked at the file an edit changed ([`SessionEvent::EditHook`]).
    pub fn answer_edit_hook(
        &mut self,
        request: &str,
        problems: Option<String>,
        _cx: &mut Context<Self>,
    ) {
        if let Some(conn) = &self.connection {
            let _ = conn.answer_edit_hook(request, problems);
        }
    }

    /// These files leave the session's review (committed, rolled back to their original text).
    pub fn forget_changed_files(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        let changes = self.model.forget_changed_files(paths);
        self.emit(changes, cx);
    }

    /// The conversation as the chat shows it.
    pub fn model(&self) -> &Session {
        &self.model
    }

    /// The tab's title: the session's title, otherwise "New Session".
    pub fn title(&self) -> SharedString {
        self.model
            .info
            .title
            .clone()
            .map(SharedString::from)
            .unwrap_or_else(|| tr("New Session").into())
    }

    pub fn session_id(&self) -> Option<&str> {
        self.model.info.session_id.as_deref()
    }

    /// The agent's session id, also before the first turn when pre-allocated by the factory.
    pub fn cli_id(&self) -> Option<&str> {
        self.session_id().or(self.options.session_id.as_deref())
    }

    /// Sends the user's message; a session whose backend exited starts again, resuming the
    /// conversation. Automated flow sessions opened via "Chat ↗" are read-only for the user.
    pub fn send(&mut self, input: UserInput, cx: &mut Context<Self>) {
        if self.is_flow() && !self.builder {
            let changes = self.model.push_notice(Notice::Error {
                kind: "flow_read_only".into(),
                text: tr("This session belongs to an automation and is read-only.").into(),
            });
            self.emit(changes, cx);
            return;
        }
        self.send_inner(input, cx);
    }

    /// Sends a prompt driven by `flux-flow` into a flow-owned session.
    pub(crate) fn send_flow(&mut self, input: UserInput, cx: &mut Context<Self>) {
        if !self.is_flow() {
            return;
        }
        self.send_inner(input, cx);
    }

    fn send_inner(&mut self, input: UserInput, cx: &mut Context<Self>) {
        self.send_inner_as(input, None, cx);
    }

    /// Sends `input`; the agent reads `agent_text` instead of its text when given, and a builder's
    /// hidden context in front of it.
    fn send_inner_as(
        &mut self,
        input: UserInput,
        agent_text: Option<String>,
        cx: &mut Context<Self>,
    ) {
        // The saved conversation first: the message goes once it is read.
        if self.history.state != HistoryState::InMemory {
            self.history.inputs.push((input, agent_text));
            return self.ensure_loaded(cx);
        }
        if !self.region_wait.inputs.is_empty() {
            self.region_wait.inputs.push(input);
            return;
        }
        let fresh = self.connection.is_none() || !self.model.is_working();
        let agent_id = self.agent_id().clone();
        match region_guard::gate_for(agent_id.as_str(), fresh, cx) {
            Gate::Go => {}
            Gate::Wait => {
                self.region_wait.inputs.push(input);
                self.wait_for_region(cx);
                return;
            }
            Gate::Refuse(refusal) => {
                self.refused(&refusal, cx);
                cx.emit(SessionEvent::Unsent(vec![input]));
                return;
            }
        }
        if self.connection.is_none() {
            if let Some(id) = self.model.info.session_id.clone() {
                self.options.session_id = Some(id);
                self.options.resume = true;
            }
            self.start(cx);
        }
        self.deliver_held(false, cx);
        let mut sent = input.clone();
        if let Some(text) = agent_text {
            sent.text = text;
        }
        if let Some(context) = self.hidden_context.as_ref().and_then(|context| context(cx)) {
            sent.text = format!("{context}\n\n{}", sent.text);
        }
        let Some(conn) = &self.connection else {
            return;
        };
        match conn.send(sent) {
            Ok(uuid) => {
                let changes = self.model.push_user(uuid, &input);
                self.emit(changes, cx);
            }
            Err(err) => {
                let changes = self.model.push_notice(Notice::Error {
                    kind: "send_failed".into(),
                    text: err.to_string(),
                });
                self.emit(changes, cx);
            }
        }
    }

    /// Where the message `id` can be edited from (its parent in the saved conversation).
    pub fn edit_point(
        &self,
        id: EntryId,
        cx: &mut Context<Self>,
    ) -> Task<Result<EditPoint, String>> {
        if !self.factory.capabilities().edit_and_resend {
            return Task::ready(Err(
                tr("Editing messages isn't supported by this agent").to_string()
            ));
        }
        let uuid = self
            .model
            .entries
            .iter()
            .find_map(|entry| match &entry.kind {
                EntryKind::User(user) if entry.id == id => Some(user.uuid.clone()),
                _ => None,
            });
        let Some(uuid) = uuid else {
            return Task::ready(Err(tr("The message isn't in the conversation").to_string()));
        };
        let Some(session_id) = self.model.info.session_id.clone() else {
            return Task::ready(Ok(EditPoint {
                from: id,
                resume_at: None,
            }));
        };
        let missing = tr("The session's record doesn't have this message").to_string();
        let Some(uuid) = uuid else {
            return Task::ready(Err(missing));
        };
        let factory = self.factory.clone();
        let settings = self.options.settings.clone();
        let cwd = self.options.cwd.clone();
        cx.background_spawn(async move {
            match factory.message_parent(&settings, &cwd, &session_id, &uuid) {
                Ok(Some(resume_at)) => Ok(EditPoint {
                    from: id,
                    resume_at,
                }),
                Ok(None) => Err(missing),
                Err(err) => Err(err.to_string()),
            }
        })
    }

    /// Sends an edited message: drops entries from `point.from` onward and restarts the backend
    /// cut at `point.resume_at`.
    pub fn send_edited(&mut self, point: EditPoint, input: UserInput, cx: &mut Context<Self>) {
        if self.is_flow() {
            return;
        }
        self.held.retain(|id| *id < point.from);
        let dropped: Vec<EntryId> = self
            .shells
            .keys()
            .filter(|id| **id >= point.from)
            .copied()
            .collect();
        for id in dropped {
            if let Some(run) = self.shells.remove(&id)
                && let Some(process) = &run.process
            {
                process.stop();
            }
        }
        let working = self.model.is_working();
        let changes = self.model.truncate_from(point.from);
        self.emit(changes, cx);
        self.restart = Some(Restart {
            resume_at: point.resume_at,
            input,
        });
        let Some(conn) = &self.connection else {
            return self.restart_now(cx);
        };
        if working {
            let _ = conn.interrupt();
        }
        conn.close();
    }

    fn restart_now(&mut self, cx: &mut Context<Self>) {
        let Some(restart) = self.restart.take() else {
            return;
        };
        let resume_id = restart
            .resume_at
            .as_ref()
            .and_then(|_| self.model.info.session_id.clone());
        self.options.resume = resume_id.is_some();
        self.options.session_id = resume_id.or_else(|| self.factory.new_session_id());
        self.options.resume_at = restart.resume_at;
        self.start(cx);
        self.options.resume_at = None;
        self.send(restart.input, cx);
    }

    /// Flux put files back as they were before the agent's edits.
    pub fn files_restored(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let unchanged: Vec<PathBuf> = paths
            .iter()
            .filter(|path| {
                self.model.changed_file(path).is_some_and(|file| {
                    let disk = std::fs::read_to_string(path).ok();
                    disk.as_deref() == file.original.as_deref()
                })
            })
            .cloned()
            .collect();
        if !unchanged.is_empty() {
            self.forget_changed_files(&unchanged, cx);
        }
        cx.emit(SessionEvent::FilesChanged(paths));
        cx.notify();
    }

    /// Answers a pending request (permission, edit, questions, plan approval).
    pub fn answer(&mut self, request: &str, answer: Answer, cx: &mut Context<Self>) {
        if self.plugin_tools.card(request).is_some() {
            let choice = match answer {
                Answer::Allow { .. } => ConfirmChoice::Confirmed,
                _ => ConfirmChoice::Rejected,
            };
            return self.choose_on_card(request, choice, cx);
        }
        if self.model.pending(request).is_none() {
            return;
        }
        if let Some(conn) = &self.connection {
            let _ = conn.answer(request, answer.clone());
        }
        let changes = self.model.resolve(request, &answer);
        self.emit(changes, cx);
    }

    /// Runs a `!` shell command in the project root with the user's login-shell environment.
    pub fn run_shell(&mut self, command: String, answer: bool, cx: &mut Context<Self>) {
        if self.is_flow() {
            return;
        }
        let command = command.trim().to_string();
        if command.is_empty() {
            return;
        }
        let (id, changes) = self.model.start_shell(command.clone());
        self.emit(changes, cx);
        let cwd = self.options.cwd.clone();
        let line = command.clone();
        let shell_program = self
            .factory
            .shell_program()
            .unwrap_or_else(shell::user_shell);
        let started = cx.background_spawn(async move {
            shell::spawn(&line, &cwd, &shell_program, Some(flux_plugin::login_env()))
        });
        let pump =
            cx.spawn(
                async move |this: WeakEntity<Self>, cx: &mut AsyncApp| match started.await {
                    Ok((process, mut events)) => {
                        let started = this.update(cx, |this, _| match this.shells.get_mut(&id) {
                            Some(run) => {
                                if run.stopped {
                                    process.stop();
                                }
                                run.process = Some(process);
                                true
                            }
                            None => false,
                        });
                        if !matches!(started, Ok(true)) {
                            return;
                        }
                        while let Some(event) = events.next().await {
                            if this
                                .update(cx, |this, cx| this.shell_event(id, event, cx))
                                .is_err()
                            {
                                break;
                            }
                        }
                    }
                    Err(err) => {
                        this.update(cx, |this, cx| this.shell_failed(id, err.to_string(), cx))
                            .ok();
                    }
                },
            );
        self.shells.insert(
            id,
            ShellRun {
                command,
                process: None,
                stdout: String::new(),
                stderr: String::new(),
                exit_code: None,
                stopped: false,
                ended: false,
                answer,
                _pump: Some(pump),
            },
        );
        self.update_shell_ticker(cx);
    }

    pub fn stop_shell(&mut self, id: EntryId, _cx: &mut Context<Self>) {
        let Some(run) = self.shells.get_mut(&id).filter(|run| !run.ended) else {
            return;
        };
        run.stopped = true;
        if let Some(process) = &run.process {
            process.stop();
        }
    }

    pub fn running_shell(&self) -> Option<EntryId> {
        self.shells
            .iter()
            .filter(|(_, run)| !run.ended)
            .map(|(id, _)| *id)
            .max()
    }

    fn shell_event(&mut self, id: EntryId, event: ShellEvent, cx: &mut Context<Self>) {
        let Some(run) = self.shells.get_mut(&id) else {
            return;
        };
        match event {
            ShellEvent::Stdout(text) => {
                keep(&mut run.stdout, &text);
                let changes = self.model.shell_output(id, &text);
                self.emit(changes, cx);
            }
            ShellEvent::Stderr(text) => {
                keep(&mut run.stderr, &text);
                let changes = self.model.shell_output(id, &text);
                self.emit(changes, cx);
            }
            ShellEvent::Exited { code, duration } => {
                run.ended = true;
                run.exit_code = code;
                run.process = None;
                let state = if run.stopped {
                    ShellState::Stopped
                } else {
                    ShellState::Done
                };
                let changes = self.model.shell_ended(id, state, code, Some(duration));
                self.emit(changes, cx);
                self.held.push(id);
                self.deliver_when_idle(cx);
            }
        }
    }

    fn shell_failed(&mut self, id: EntryId, error: String, cx: &mut Context<Self>) {
        let Some(run) = self.shells.get_mut(&id) else {
            return;
        };
        run.ended = true;
        run.stderr = error.clone();
        let mut changes = self.model.shell_output(id, &error);
        changes.extend(self.model.shell_ended(id, ShellState::Failed, None, None));
        self.emit(changes, cx);
        self.held.push(id);
        self.deliver_when_idle(cx);
    }

    fn deliver_when_idle(&mut self, cx: &mut Context<Self>) {
        let busy = matches!(
            self.model.status,
            Status::Working { .. } | Status::WaitingForUser | Status::Starting
        );
        if self.held.is_empty() || busy && self.connection.is_some() {
            return;
        }
        let respond = self
            .held
            .iter()
            .any(|id| self.shells.get(id).is_some_and(|run| run.answer));
        if !self.factory.capabilities().shell_context_without_turn && !respond {
            // Agents without quiet context keep shell runs held until the next user message.
            return;
        }
        self.deliver_held(respond, cx);
    }

    fn deliver_held(&mut self, respond: bool, cx: &mut Context<Self>) {
        if self.held.is_empty() {
            return;
        }
        let held = std::mem::take(&mut self.held);
        if self.connection.is_none() {
            if let Some(id) = self.model.info.session_id.clone() {
                self.options.session_id = Some(id);
                self.options.resume = true;
            }
            self.start(cx);
        }
        if self.connection.is_none() {
            self.held = held;
            return;
        }
        let quiet_supported = self.factory.capabilities().shell_context_without_turn;
        let last = held.len() - 1;
        for (index, id) in held.into_iter().enumerate() {
            let Some(run) = self.shells.remove(&id) else {
                continue;
            };
            let Some(conn) = &self.connection else {
                return;
            };
            let query = respond && index == last;
            let mut stderr = run.stderr;
            if run.stopped {
                if !stderr.is_empty() && !stderr.ends_with('\n') {
                    stderr.push('\n');
                }
                stderr.push_str("(stopped by the user)");
            }
            if quiet_supported {
                let _ = conn.send_shell_context(
                    &run.command,
                    &run.stdout,
                    &stderr,
                    run.exit_code,
                    query,
                );
            } else {
                let text =
                    shell::format_prompt_context(&run.command, &run.stdout, &stderr, run.exit_code);
                let _ = conn.send(UserInput {
                    text,
                    images: Vec::new(),
                    priority: None,
                });
            }
            let changes = self.model.shell_delivered(id);
            self.emit(changes, cx);
        }
    }

    fn update_shell_ticker(&mut self, cx: &mut Context<Self>) {
        if self.shell_ticker.is_some() {
            return;
        }
        self.shell_ticker = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(SHELL_TICK).await;
                let running = this.update(cx, |this, cx| {
                    let running = this.running_shell().is_some();
                    if running {
                        cx.emit(SessionEvent::Changed);
                        cx.notify();
                    } else {
                        this.shell_ticker = None;
                    }
                    running
                });
                if !matches!(running, Ok(true)) {
                    break;
                }
            }
        }));
    }

    /// Stops the running turn (Esc).
    pub fn interrupt(&mut self, cx: &mut Context<Self>) {
        if let Some(conn) = &self.connection {
            let _ = conn.interrupt();
        }
        self.end_plugin_calls(None, CallEnd::Interrupted, cx);
    }

    /// Takes back a message queued while a turn runs.
    pub fn cancel_queued(&mut self, uuid: &str, _cx: &mut Context<Self>) {
        if let Some(conn) = &self.connection {
            let _ = conn.cancel_queued(uuid);
        }
    }

    /// `None` — the account's default model.
    pub fn set_model(&mut self, model: Option<String>, cx: &mut Context<Self>) {
        self.options.model = model.clone();
        if let Some(conn) = &self.connection {
            let _ = conn.set_model(model.as_deref());
        } else {
            self.model.info.model = model;
            cx.emit(SessionEvent::Changed);
            cx.notify();
        }
    }

    /// Sets the active mode by wire ID (`"acceptEdits"`, `"plan"`, …).
    /// Ignored on flow-owned sessions so opening "Chat ↗" can never weaken sandbox enforcement.
    pub fn set_mode(&mut self, mode_id: String, cx: &mut Context<Self>) {
        if self.is_flow() {
            return;
        }
        self.options.mode = Some(mode_id.clone());
        if let Some(conn) = &self.connection {
            let _ = conn.set_mode(&mode_id);
        } else {
            self.model.info.mode = mode_id;
            cx.emit(SessionEvent::Changed);
            cx.notify();
        }
    }

    /// Sets the active mode by semantic [`ModeRole`].
    pub fn set_mode_role(&mut self, role: ModeRole, cx: &mut Context<Self>) {
        if self.is_flow() {
            return;
        }
        let modes = if self.model.info.available_modes.is_empty() {
            self.factory.default_modes()
        } else {
            self.model.info.available_modes.clone()
        };
        if let Some(option) = find_mode_by_role(&modes, role) {
            self.set_mode(option.id.clone(), cx);
        }
    }

    /// `None` — the model's default effort.
    pub fn set_effort(&mut self, effort: Option<String>, cx: &mut Context<Self>) {
        self.options.effort = effort.clone();
        if let Some(conn) = &self.connection {
            let _ = conn.set_effort(effort.as_deref());
        } else {
            self.model.info.effort = effort;
            cx.emit(SessionEvent::Changed);
            cx.notify();
        }
    }

    pub fn rename(&mut self, title: String, cx: &mut Context<Self>) {
        let native_rename = self.factory.capabilities().rename_session;
        let has_connection = self.connection.is_some();
        let is_draft = self.is_draft();
        let cli_id = self.cli_id().map(str::to_string);
        match self.titles.plan_rename(
            &title,
            native_rename,
            has_connection,
            is_draft,
            cli_id.as_deref(),
        ) {
            RenameAction::Ignore => {}
            RenameAction::SendNative(title) => {
                if let Some(conn) = &self.connection
                    && matches!(
                        conn.rename(&title),
                        Err(flux_agent::AgentError::Unsupported(_))
                    )
                {
                    self.apply_custom_title(title, cx);
                }
            }
            RenameAction::QueueNative {
                title,
                start_backend,
            } => {
                self.set_local_title(title, cx);
                if start_backend {
                    self.ensure_started(cx);
                }
            }
            RenameAction::ApplyCustom { title, persist_id } => {
                if let Some(id) = persist_id {
                    crate::agents::history::save_session_title(
                        self.agent_id().as_str(),
                        &id,
                        &title,
                    );
                }
                self.set_local_title(title, cx);
            }
        }
    }

    fn apply_custom_title(&mut self, title: String, cx: &mut Context<Self>) {
        self.titles.set_custom(title.clone());
        if let Some(id) = self.cli_id() {
            crate::agents::history::save_session_title(self.agent_id().as_str(), id, &title);
        }
        self.set_local_title(title, cx);
    }

    fn set_local_title(&mut self, title: String, cx: &mut Context<Self>) {
        self.model.info.title = Some(title);
        cx.emit(SessionEvent::Title);
        cx.notify();
    }

    /// Stops a background command or agent.
    pub fn stop_task(&mut self, task_id: String, _cx: &mut Context<Self>) {
        if let Some(conn) = &self.connection {
            let _ = conn.stop_task(&task_id);
        }
    }

    /// Refreshes context window usage if supported.
    pub fn refresh_context(&mut self, _cx: &mut Context<Self>) {
        if let Some(conn) = &self.connection {
            let _ = conn.refresh_context();
        }
    }

    /// Ends the backend process (the window closes, the session closes).
    pub fn shutdown(&mut self) {
        for run in self.shells.values() {
            if let Some(process) = &run.process {
                process.stop();
            }
        }
        self.shells.clear();
        self.held.clear();
        self.shell_ticker = None;
        if let Some(conn) = self.connection.take() {
            conn.close();
            self.model.apply_event(AgentEvent::Exited {
                code: Some(0),
                stderr: Vec::new(),
            });
        }
        self._pump = None;
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        // A flow step's history is only read: no backend, no resume.
        if self.history_only {
            return;
        }
        // The saved conversation first: what the backend adds goes after it.
        if self.history.state != HistoryState::InMemory {
            self.history.start = true;
            return self.ensure_loaded(cx);
        }
        let agent_id = self.agent_id().clone();
        match region_guard::gate_for(agent_id.as_str(), true, cx) {
            Gate::Go => {}
            Gate::Wait => {
                self.region_wait.start = true;
                return self.wait_for_region(cx);
            }
            Gate::Refuse(refusal) => return self.refused(&refusal, cx),
        }
        if matches!(
            self.model.status,
            Status::Draft | Status::Idle | Status::Exited { .. }
        ) {
            self.model.status = Status::Starting;
            cx.emit(SessionEvent::Status);
            cx.notify();
        }
        let claude_settings = crate::base::settings::claude(cx);
        let mut options = self.options.clone();
        options.settings =
            crate::base::agent_registry::agent_settings(self.factory.descriptor().id.as_str(), cx);
        match &self.origin {
            SessionOrigin::User => {
                options.report_edit_problems = claude_settings.report_problems;
                if claude_settings.flux_tools && self.factory.capabilities().mcp_tools {
                    let mut specs = crate::agents::tools::specs();
                    let taken: Vec<String> = specs.iter().map(|spec| spec.name.clone()).collect();
                    specs.extend(self.plugin_tools.refresh(&taken, cx));
                    options.mcp_tools = specs;
                } else {
                    options.mcp_tools.clear();
                }
            }
            SessionOrigin::Flow(policy) => {
                options.report_edit_problems = false;
                options.strip_user_extra_args = true;
                options.settings.extra_args.clear();
                let (builtin_tools, disallowed_tools) = policy.cli_tool_restrictions();
                options.builtin_tools = builtin_tools;
                options.disallowed_tools = disallowed_tools;
                if self.factory.capabilities().mcp_tools {
                    // Only advertise plugin MCP tools allowed by `FlowToolFilter` (built-in
                    // editor workspace tools are not available in detached background runs).
                    options.mcp_tools = self.plugin_tools.refresh(&[], cx);
                } else {
                    options.mcp_tools.clear();
                }
            }
        }

        let (conn, events) = match self.factory.start_session(options) {
            Ok(started) => started,
            Err(err) => {
                let changes = self.model.apply_event(AgentEvent::Exited {
                    code: None,
                    stderr: vec![err.to_string()],
                });
                self.emit(changes, cx);
                return;
            }
        };
        self.connection = Some(conn);
        self._pump = Some(
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                let mut events = events;
                while let Some(event) = events.next().await {
                    if this.update(cx, |this, cx| this.handle(event, cx)).is_err() {
                        break;
                    }
                }
            }),
        );
    }

    fn handle(&mut self, event: AgentEvent, cx: &mut Context<Self>) {
        if self.restart.is_some() {
            if matches!(event, AgentEvent::Exited { .. }) {
                self.connection = None;
                self.end_plugin_calls(None, CallEnd::Withdrawn, cx);
                cx.spawn(async move |this, cx| {
                    this.update(cx, |this, cx| this.restart_now(cx)).ok();
                })
                .detach();
            }
            return;
        }
        match &event {
            AgentEvent::PendingRequest(pending)
                if matches!(self.origin, SessionOrigin::Flow(_)) =>
            {
                if let SessionOrigin::Flow(policy) = &self.origin {
                    let (answer, foreign_text) =
                        flow_permission_decision(pending, policy, &self.plugin_tools);
                    if foreign_text {
                        self.turn_read_foreign_text = true;
                    }
                    if let Some(conn) = &self.connection {
                        let _ = conn.answer(&pending.id, answer);
                    }
                }
                return;
            }
            AgentEvent::ToolStart { name, .. } if self.is_flow() => {
                if is_web_tool(name) {
                    self.turn_read_foreign_text = true;
                }
            }
            AgentEvent::McpToolCall {
                request_id,
                tool,
                arguments,
                tool_use_id,
            } => {
                if self.plugin_tools.tool(tool).is_some() {
                    if self.is_flow() {
                        match self.plugin_tools.check_flow_call(tool, arguments) {
                            Ok(is_foreign) => {
                                if is_foreign {
                                    self.turn_read_foreign_text = true;
                                }
                            }
                            Err(error) => {
                                self.answer_tool(request_id, ToolOutput::error(error), cx);
                                return;
                            }
                        }
                    }
                    let resolved_id = tool_use_id.clone().or_else(|| {
                        // ACP's stdio MCP bridge does not receive ACP's `toolCallId`: match the
                        // latest running/waiting tool entry for this Flux MCP tool so plugin step
                        // summaries, excerpts, and confirmation cards attach to the right step.
                        self.model.entries.iter().rev().find_map(|entry| {
                            if let EntryKind::Tool(t) = &entry.kind
                                && matches!(t.state, ToolState::Running | ToolState::Waiting)
                                && flux_agent::mcp::flux_tool(&t.name) == Some(tool.as_str())
                            {
                                Some(t.tool_use_id.clone())
                            } else {
                                None
                            }
                        })
                    });
                    let session = cx.weak_entity();
                    let started = self.plugin_tools.start_call(
                        request_id,
                        tool,
                        arguments.clone(),
                        resolved_id,
                        session,
                        cx,
                    );
                    if let Err(error) = started {
                        self.answer_tool(request_id, ToolOutput::error(error), cx);
                    }
                } else {
                    if let SessionOrigin::Flow(policy) = &self.origin
                        && (tool == "open_file" || !policy.allow_workspace_tools || policy.tainted)
                    {
                        self.answer_tool(
                            request_id,
                            ToolOutput::error(
                                "Workspace tools are disabled in this automation run.",
                            ),
                            cx,
                        );
                        return;
                    }
                    cx.emit(SessionEvent::ToolCall {
                        request: request_id.clone(),
                        tool: tool.clone(),
                        input: arguments.clone(),
                    });
                }
                return;
            }
            AgentEvent::McpCallCancelled { request_id } => {
                self.plugin_tools.withdraw(request_id, cx);
                return;
            }
            AgentEvent::EditHook { request_id, path } => {
                cx.emit(SessionEvent::FilesChanged(vec![path.clone()]));
                cx.emit(SessionEvent::EditHook {
                    request: request_id.clone(),
                    path: path.clone(),
                });
                let request = request_id.clone();
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(EDIT_HOOK_WAIT).await;
                    this.update(cx, |this, cx| this.answer_edit_hook(&request, None, cx))
                        .ok();
                })
                .detach();
                return;
            }
            AgentEvent::Exited { .. } => {
                self.connection = None;
                self.end_plugin_calls(None, CallEnd::Withdrawn, cx);
            }
            AgentEvent::TitleUpdated(_)
                if self
                    .titles
                    .should_ignore_agent_title(self.factory.capabilities().rename_session) =>
            {
                return;
            }
            _ => {}
        }
        let is_ready = matches!(&event, AgentEvent::Ready { .. });
        let default_model_seen = match &event {
            AgentEvent::Ready {
                current_model: Some(model),
                ..
            } if !self.options.resume && self.default_model.as_deref() != Some(model.as_str()) => {
                self.default_model = Some(model.clone());
                true
            }
            _ => false,
        };
        let catalog = default_model_seen
            || match &event {
                AgentEvent::Ready {
                    models, commands, ..
                } => !models.is_empty() || !commands.is_empty(),
                AgentEvent::ConfigUpdated { models, .. } => {
                    models.as_ref().is_some_and(|m| !m.is_empty())
                }
                AgentEvent::CommandsUpdated(commands) => !commands.is_empty(),
                _ => false,
            };
        let mut changes = self.model.apply_event(event);
        if is_ready {
            let native_rename = self.factory.capabilities().rename_session;
            let session_id = self.model.info.session_id.as_deref();
            match self.titles.on_ready(native_rename, session_id) {
                ReadyTitleAction::SendNative(title) => {
                    if let Some(conn) = &self.connection
                        && matches!(
                            conn.rename(&title),
                            Err(flux_agent::AgentError::Unsupported(_))
                        )
                    {
                        self.apply_custom_title(title, cx);
                    }
                }
                ReadyTitleAction::PersistCustom { id, title } => {
                    crate::agents::history::save_session_title(
                        self.agent_id().as_str(),
                        &id,
                        &title,
                    );
                }
                ReadyTitleAction::None => {}
            }
        }
        if catalog {
            cx.emit(SessionEvent::Catalog);
        }
        if matches!(self.model.status, Status::Working { .. })
            && self
                .model
                .pending
                .iter()
                .any(|pending| self.plugin_tools.card(&pending.id).is_some())
        {
            self.model.status = Status::WaitingForUser;
            changes.push(Change::Status);
        }
        self.emit(changes, cx);
    }

    // --- The country check ---

    pub fn waits_for_region(&self) -> bool {
        !self.region_wait.inputs.is_empty()
    }

    fn watch_region(&mut self, cx: &mut Context<Self>) {
        let Some(guard) = region_guard::global(cx) else {
            return;
        };
        self._region = Some(cx.subscribe(&guard, |this, _, event, cx| {
            if let RegionEvent::Blocked { agent_id, refusal } = event
                && agent_id == this.agent_id()
            {
                this.stop_for_region(refusal, cx);
            }
        }));
    }

    fn wait_for_region(&mut self, cx: &mut Context<Self>) {
        cx.emit(SessionEvent::Changed);
        cx.notify();
        if self.region_wait.waiting {
            return;
        }
        self.region_wait.waiting = true;
        let this = cx.weak_entity();
        let agent_id = self.agent_id().clone();
        region_guard::wait_for(agent_id.as_str(), cx, move |outcome, cx| {
            this.update(cx, |this, cx| this.region_answered(outcome, cx))
                .ok();
        });
    }

    fn region_answered(&mut self, outcome: Result<(), Refusal>, cx: &mut Context<Self>) {
        self.region_wait.waiting = false;
        let start = std::mem::take(&mut self.region_wait.start);
        let inputs = std::mem::take(&mut self.region_wait.inputs);
        match outcome {
            Ok(()) => {
                if start && self.connection.is_none() {
                    self.start(cx);
                }
                for input in inputs {
                    self.send_inner(input, cx);
                }
                self.deliver_when_idle(cx);
            }
            Err(refusal) => {
                self.refused(&refusal, cx);
                if !inputs.is_empty() {
                    cx.emit(SessionEvent::Unsent(inputs));
                }
            }
        }
        cx.emit(SessionEvent::Changed);
        cx.notify();
    }

    fn refused(&mut self, refusal: &Refusal, cx: &mut Context<Self>) {
        let changes = self.model.push_notice(Notice::Blocked {
            country: refusal.country.clone(),
        });
        self.emit(changes, cx);
    }

    fn stop_for_region(&mut self, refusal: &Refusal, cx: &mut Context<Self>) {
        let mut unsent = std::mem::take(&mut self.region_wait.inputs);
        self.region_wait.start = false;
        if let Some(restart) = self.restart.take() {
            unsent.push(restart.input);
        }
        if let Some(conn) = self.connection.take() {
            conn.kill();
            self._pump = None;
            let queued: Vec<UserInput> = self
                .model
                .entries
                .iter()
                .filter_map(|entry| match &entry.kind {
                    EntryKind::User(user) if user.queued => Some(UserInput {
                        text: user.text.clone(),
                        images: user.images.clone(),
                        priority: None,
                    }),
                    _ => None,
                })
                .collect();
            unsent.splice(0..0, queued);
            self.refused(refusal, cx);
            let changes = self.model.apply_event(AgentEvent::Exited {
                code: Some(0),
                stderr: Vec::new(),
            });
            self.emit(changes, cx);
        } else if !unsent.is_empty() {
            self.refused(refusal, cx);
        }
        if !unsent.is_empty() {
            cx.emit(SessionEvent::Unsent(unsent));
        }
    }

    fn emit(&mut self, changes: Vec<Change>, cx: &mut Context<Self>) {
        if changes.is_empty() {
            return;
        }
        let only_redraw = changes.iter().all(|change| {
            matches!(
                change,
                Change::Entries
                    | Change::Info
                    | Change::Context
                    | Change::Tasks
                    | Change::Background
                    | Change::Queue
            )
        });
        if only_redraw {
            self.redraw_on_tick(cx);
            return;
        }
        let mut redraw = false;
        let mut finished = false;
        let mut status = false;
        for change in changes {
            let event = match change {
                Change::Entries
                | Change::Info
                | Change::Context
                | Change::Tasks
                | Change::Background
                | Change::Queue => {
                    redraw = true;
                    continue;
                }
                Change::Status => {
                    status = true;
                    SessionEvent::Status
                }
                Change::PendingAdded(id) => SessionEvent::PendingAdded(id),
                Change::PendingRemoved(id) => SessionEvent::PendingRemoved(id),
                Change::TurnFinished { is_error } => {
                    finished = true;
                    SessionEvent::TurnFinished { is_error }
                }
                Change::Idle => {
                    status = true;
                    SessionEvent::Idle
                }
                Change::Title => SessionEvent::Title,
                Change::Limits => SessionEvent::Limits,
                Change::FilesChanged(paths) => SessionEvent::FilesChanged(paths),
                Change::Exited => SessionEvent::Exited,
            };
            cx.emit(event);
        }
        if redraw {
            cx.emit(SessionEvent::Changed);
        }
        if finished {
            self.refresh_context(cx);
        }
        cx.notify();
        if status {
            let agent_id = self.agent_id().clone();
            region_guard::note_working_for(
                agent_id.as_str(),
                cx.entity_id(),
                self.model.is_working(),
                cx,
            );
        }
        if status && !self.held.is_empty() {
            self.deliver_when_idle(cx);
        }
    }

    fn redraw_on_tick(&mut self, cx: &mut Context<Self>) {
        if self.redraw_pending {
            return;
        }
        self.redraw_pending = true;
        let wait = gpui::until_next_animation_tick();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            this.update(cx, |this, cx| {
                this.redraw_pending = false;
                cx.emit(SessionEvent::Changed);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

fn is_web_tool(name: &str) -> bool {
    matches!(
        name,
        "WebFetch" | "WebSearch" | "search_web" | "read_url_content" | "fetch_url"
    )
}

fn is_pure_read_builtin_tool(name: &str) -> bool {
    matches!(
        name,
        "Read"
            | "Glob"
            | "Grep"
            | "LS"
            | "View"
            | "read_file"
            | "list_dir"
            | "find_by_name"
            | "grep_search"
    )
}

fn is_worktree_file_builtin_tool(name: &str) -> bool {
    is_pure_read_builtin_tool(name)
        || matches!(
            name,
            "Edit"
                | "Write"
                | "MultiEdit"
                | "NotebookEdit"
                | "NotebookRead"
                | "write_file"
                | "edit_file"
                | "replace_file_content"
                | "multi_replace_file_content"
        )
}

fn is_shell_builtin_tool(name: &str) -> bool {
    matches!(
        name,
        "Bash" | "bash" | "Shell" | "shell" | "run_shell_command" | "execute_command"
    )
}

fn path_stays_inside_worktree(raw: &std::path::Path, worktree_root: &std::path::Path) -> bool {
    let Ok(canon_root) = std::fs::canonicalize(worktree_root) else {
        return false;
    };
    let joined = if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        canon_root.join(raw)
    };
    let mut normalized = PathBuf::new();
    for comp in joined.components() {
        match comp {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if !normalized.pop() {
                    return false;
                }
            }
            other => normalized.push(other),
        }
    }
    // Canonicalize the nearest existing ancestor to defeat symlink escapes.
    let mut probe = normalized.as_path();
    let mut tail = Vec::new();
    let resolved = loop {
        if let Ok(canon) = std::fs::canonicalize(probe) {
            let mut full = canon;
            for seg in tail.into_iter().rev() {
                full.push(seg);
            }
            break full;
        }
        let Some(name) = probe.file_name() else {
            return false;
        };
        tail.push(name.to_os_string());
        let Some(parent) = probe.parent() else {
            return false;
        };
        probe = parent;
    };
    resolved == canon_root || resolved.starts_with(&canon_root)
}

/// Returns true if `raw` targets `.claude/` or `.git` metadata inside the worktree (blocked for
/// writes so an automated agent cannot plant `.claude/settings.json` hooks or alter `.git/config`).
fn path_targets_protected_metadata(raw: &std::path::Path) -> bool {
    raw.components().any(|comp| {
        if let std::path::Component::Normal(seg) = comp {
            seg == ".claude" || seg == ".git"
        } else {
            false
        }
    })
}

fn is_file_write_builtin_tool(name: &str) -> bool {
    matches!(
        name,
        "Edit"
            | "Write"
            | "MultiEdit"
            | "NotebookEdit"
            | "write_file"
            | "edit_file"
            | "replace_file_content"
            | "multi_replace_file_content"
    )
}

fn tool_input_paths_stay_in_worktree(
    input: &serde_json::Value,
    worktree_root: &std::path::Path,
    forbid_metadata_write: bool,
) -> bool {
    const KEYS: &[&str] = &[
        "file_path",
        "path",
        "directory",
        "dir",
        "target_file",
        "notebook_path",
    ];
    let Some(obj) = input.as_object() else {
        return true;
    };
    for key in KEYS {
        if let Some(val) = obj.get(*key).and_then(|v| v.as_str()) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                let p = std::path::Path::new(trimmed);
                if !path_stays_inside_worktree(p, worktree_root) {
                    return false;
                }
                if forbid_metadata_write && path_targets_protected_metadata(p) {
                    return false;
                }
            }
        }
    }
    for key in ["pattern", "glob"] {
        if let Some(val) = obj.get(key).and_then(|v| v.as_str()) {
            let trimmed = val.trim();
            if trimmed.starts_with('/')
                || trimmed.starts_with('~')
                || trimmed.starts_with("..")
                || trimmed.contains("/../")
                || trimmed.contains("\\..\\")
            {
                return false;
            }
        }
    }
    true
}

fn normalize_shell_token(raw: &str) -> String {
    let unquoted = raw.trim_matches(|c| matches!(c, '\'' | '"' | '`'));
    unquoted.trim_start_matches('\\').to_ascii_lowercase()
}

fn shell_command_basename(token: &str) -> &str {
    token.rsplit(['/', '\\']).next().unwrap_or(token)
}

fn check_worktree_shell_command(cmd: &str, policy: &FlowSessionPolicy) -> Result<(), &'static str> {
    if policy.tainted {
        return Err("Shell commands are blocked while handling external text.");
    }
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return Err("Empty shell command denied.");
    }
    let lower = trimmed.to_ascii_lowercase();
    let tokens: Vec<String> = trimmed
        .split(|c: char| c.is_whitespace() || matches!(c, ';' | '|' | '&' | '(' | ')'))
        .filter(|t| !t.is_empty())
        .map(normalize_shell_token)
        .filter(|t| !t.is_empty())
        .collect();

    if tokens
        .iter()
        .any(|t| matches!(shell_command_basename(t), "sudo" | "eval" | "su"))
    {
        return Err("Privileged or dynamic eval commands are blocked in automated flows.");
    }
    if lower.contains("rm -rf /")
        || lower.contains("rm -fr /")
        || lower.contains("rm -rf ~")
        || lower.contains(".claude/settings")
    {
        return Err(
            "Destructive or configuration-tampering commands are blocked in automated flows.",
        );
    }

    for (idx, tok) in tokens.iter().enumerate() {
        if shell_command_basename(tok) == "git" {
            let rest = &tokens[idx + 1..];
            if rest
                .iter()
                .any(|t| t == "-c" || t == "--git-dir" || t == "--work-tree")
            {
                return Err(
                    "`git` directory/config override flags are blocked in automated flows.",
                );
            }
            if let Some(push_pos) = rest.iter().position(|t| t == "push") {
                if !policy.allow_git_push {
                    return Err("`git push` is disabled for this automation node.");
                }
                let push_args = &rest[push_pos + 1..];
                let mut positional: Vec<&str> = Vec::new();
                for arg in push_args {
                    if arg.starts_with("--for")
                        || arg == "--mirror"
                        || arg == "--all"
                        || arg == "--delete"
                        || arg == "-d"
                        || arg.starts_with('+')
                        || arg.contains(":+")
                    {
                        return Err(
                            "Force, mirror, all, or delete push is blocked in automated flows.",
                        );
                    }
                    if arg.starts_with('-') && !arg.starts_with("--") {
                        if arg[1..].contains('f') || arg[1..].contains('d') {
                            return Err("Force or delete push flag is blocked in automated flows.");
                        }
                        continue;
                    }
                    if arg.starts_with("--") {
                        continue;
                    }
                    positional.push(arg.as_str());
                }
                if positional.len() < 2 {
                    return Err(
                        "Automated `git push` must name both remote and non-protected branch explicitly.",
                    );
                }
                for target in &positional[1..] {
                    let dst = target
                        .rsplit_once(':')
                        .map(|(_, d)| d)
                        .unwrap_or(target)
                        .trim_start_matches("refs/heads/");
                    if dst.is_empty()
                        || dst.eq_ignore_ascii_case("head")
                        || policy
                            .protected_branches
                            .iter()
                            .any(|p| p.eq_ignore_ascii_case(dst))
                    {
                        return Err(
                            "Pushing to HEAD or a protected branch is blocked in automated flows.",
                        );
                    }
                }
            }
        }
    }

    Ok(())
}

fn flow_permission_decision(
    pending: &Pending,
    policy: &FlowSessionPolicy,
    plugin_tools: &SessionTools,
) -> (Answer, bool) {
    let deny = |reason: &str| {
        (
            Answer::Deny {
                message: reason.to_string(),
                interrupt: false,
            },
            false,
        )
    };
    let allow = |foreign: bool| {
        (
            Answer::Allow {
                remember: Vec::new(),
            },
            foreign,
        )
    };

    if matches!(
        pending.kind,
        PendingKind::Plan { .. } | PendingKind::Questions(_)
    ) {
        return deny("Interactive plans and questions are blocked in automated flows.");
    }

    if let PendingKind::Edit(proposal) = &pending.kind {
        if policy.read_only {
            return deny("Interactive edits are blocked in read-only automated flows.");
        }
        let Some(root) = policy.worktree_root.as_deref() else {
            return deny("Code edits require an isolated git worktree.");
        };
        if path_stays_inside_worktree(&proposal.path, root)
            && !path_targets_protected_metadata(&proposal.path)
        {
            return allow(false);
        }
        return deny(
            "File edit outside the isolated worktree or into protected metadata is blocked.",
        );
    }

    if !matches!(pending.kind, PendingKind::Tool) {
        return deny("Interactive requests are blocked in automated flows.");
    }
    if is_web_tool(&pending.tool) {
        return deny("Web tools are blocked in automated flows.");
    }
    if let Some(flux_name) = flux_agent::mcp::flux_tool(&pending.tool) {
        if plugin_tools.tool(flux_name).is_some() {
            return match plugin_tools.check_flow_call(flux_name, &pending.input) {
                Ok(foreign_text) => allow(foreign_text),
                Err(reason) => deny(&reason),
            };
        }
        if flux_name != "open_file" && policy.allow_workspace_tools && !policy.tainted {
            return allow(false);
        }
        return deny("Workspace tools are disabled in this automation run.");
    }

    if !policy.read_only {
        let Some(root) = policy.worktree_root.as_deref() else {
            return deny("Code-editing sessions require an isolated git worktree.");
        };
        if is_worktree_file_builtin_tool(&pending.tool) {
            let forbid_meta = is_file_write_builtin_tool(&pending.tool);
            if tool_input_paths_stay_in_worktree(&pending.input, root, forbid_meta) {
                return allow(false);
            }
            return deny(
                "File access outside the isolated worktree or into protected metadata is blocked.",
            );
        }
        if is_shell_builtin_tool(&pending.tool) {
            let cmd = pending
                .input
                .get("command")
                .or_else(|| pending.input.get("cmd"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            return match check_worktree_shell_command(cmd, policy) {
                Ok(()) => allow(false),
                Err(reason) => deny(reason),
            };
        }
        return deny("Unsupported tool denied in worktree automation policy.");
    }

    if !policy.tainted && is_pure_read_builtin_tool(&pending.tool) {
        return allow(false);
    }
    deny("Read-only automation policy denied this tool.")
}

fn keep(kept: &mut String, text: &str) {
    shell::append(kept, text);
    if kept.len() > SHELL_KEEP {
        *kept = shell::cut(kept, SHELL_KEEP / 2);
    }
}

impl Drop for ClaudeSession {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(text: &str) -> UserInput {
        UserInput {
            text: text.into(),
            images: Vec::new(),
            priority: None,
        }
    }

    #[test]
    fn history_reads_once_then_again_after_being_let_go() {
        // Restored: on disk, read when first needed, only once at a time.
        let mut history = History::new(HistoryState::OnDisk);
        assert!(history.begin_read());
        assert_eq!(history.state, HistoryState::Reading);
        assert!(!history.begin_read());
        // A message and the backend's start wait for the read, then go in order.
        history.start = true;
        history.inputs.push((input("one"), None));
        history.inputs.push((input("two"), Some("agent".into())));
        assert!(history.has_waiting());
        let after = history.finish_read();
        assert_eq!(history.state, HistoryState::InMemory);
        assert_eq!(history.loads, 1);
        assert!(after.start);
        let texts: Vec<_> = after.inputs.iter().map(|(i, _)| i.text.as_str()).collect();
        assert_eq!(texts, ["one", "two"]);
        assert!(!history.has_waiting());
        // In memory: nothing to read.
        assert!(!history.begin_read());
        // Let go, then read again: the second read is counted.
        history.state = HistoryState::OnDisk;
        assert!(history.begin_read());
        let after = history.finish_read();
        assert!(!after.start && after.inputs.is_empty());
        assert_eq!(history.loads, 2);
    }

    #[test]
    fn a_new_session_has_nothing_to_read() {
        let mut history = History::new(HistoryState::InMemory);
        assert!(!history.begin_read());
        assert_eq!(history.loads, 0);
    }

    #[test]
    fn only_an_idle_saved_session_waiting_for_nothing_unloads() {
        let quiet = UnloadFacts {
            in_memory: true,
            saved: true,
            idle: true,
            ..UnloadFacts::default()
        };
        assert!(may_unload(quiet));
        let blocked = [
            UnloadFacts {
                in_memory: false,
                ..quiet
            },
            UnloadFacts {
                read_failed: true,
                ..quiet
            },
            UnloadFacts {
                saved: false,
                ..quiet
            },
            UnloadFacts {
                special: true,
                ..quiet
            },
            UnloadFacts {
                idle: false,
                ..quiet
            },
            UnloadFacts {
                pending: true,
                ..quiet
            },
            UnloadFacts {
                background: true,
                ..quiet
            },
            UnloadFacts {
                busy: true,
                ..quiet
            },
        ];
        for facts in blocked {
            assert!(!may_unload(facts), "{facts:?}");
        }
    }

    #[test]
    fn the_unload_threshold_is_half_an_hour() {
        assert_eq!(UNLOAD_AFTER, Duration::from_secs(1800));
    }

    #[test]
    fn gemini_live_rename_sets_custom_title_and_blocks_auto_overwrite() {
        let mut titles = TitleState::default();
        // Before any explicit rename, agent auto-titles (including refined ones) are accepted.
        assert!(!titles.should_ignore_agent_title(false));

        // Explicit rename persists under the session id and blocks future agent title updates.
        assert_eq!(
            titles.plan_rename("  Автоматизация 0.8.0  ", false, true, false, Some("s-1")),
            RenameAction::ApplyCustom {
                title: "Автоматизация 0.8.0".into(),
                persist_id: Some("s-1".into()),
            }
        );
        assert_eq!(titles.custom_title(), Some("Автоматизация 0.8.0"));
        assert!(titles.should_ignore_agent_title(false));

        // Empty / whitespace rename is ignored and leaves custom title intact.
        assert_eq!(
            titles.plan_rename("   ", false, true, false, Some("s-1")),
            RenameAction::Ignore
        );
        assert_eq!(titles.custom_title(), Some("Автоматизация 0.8.0"));
    }

    #[test]
    fn gemini_draft_rename_persists_once_ready_delivers_session_id() {
        let mut titles = TitleState::default();
        assert_eq!(
            titles.plan_rename("Flow Design", false, false, true, None),
            RenameAction::ApplyCustom {
                title: "Flow Design".into(),
                persist_id: None,
            }
        );
        assert_eq!(
            titles.on_ready(false, Some("uuid-from-agy")),
            ReadyTitleAction::PersistCustom {
                id: "uuid-from-agy".into(),
                title: "Flow Design".into(),
            }
        );
        // Custom title remains active after Ready so subsequent `session_info_update` is ignored.
        assert_eq!(titles.custom_title(), Some("Flow Design"));
        assert!(titles.should_ignore_agent_title(false));
    }

    #[test]
    fn claude_native_rename_and_draft_queue_behavior() {
        let mut titles = TitleState::default();
        // Connected Claude session sends rename natively; backend TitleUpdated is always accepted.
        assert_eq!(
            titles.plan_rename("Sprint 42", true, true, false, Some("c-1")),
            RenameAction::SendNative("Sprint 42".into())
        );
        assert!(!titles.should_ignore_agent_title(true));

        // Draft Claude session (not yet started) queues pending_native without spawning backend.
        let mut draft = TitleState::default();
        assert_eq!(
            draft.plan_rename("Draft Task", true, false, true, Some("c-draft")),
            RenameAction::QueueNative {
                title: "Draft Task".into(),
                start_backend: false,
            }
        );
        // While pending_native is queued, stale TitleUpdated won't flicker the title.
        assert!(draft.should_ignore_agent_title(true));
        // On Ready, pending_native is flushed to conn.rename and subsequent TitleUpdated is allowed.
        assert_eq!(
            draft.on_ready(true, Some("c-draft")),
            ReadyTitleAction::SendNative("Draft Task".into())
        );
        assert!(!draft.should_ignore_agent_title(true));

        // Resumed/exited Claude session (non-draft, disconnected) starts backend to persist rename.
        let mut resumed = TitleState::default();
        assert_eq!(
            resumed.plan_rename("Renamed Resumed", true, false, false, Some("c-old")),
            RenameAction::QueueNative {
                title: "Renamed Resumed".into(),
                start_backend: true,
            }
        );
    }

    #[test]
    fn switch_agent_preserves_draft_title_in_both_directions() {
        // Rename while draft is Claude, then switch to Gemini.
        let mut titles = TitleState::default();
        titles.plan_rename("My Feature", true, false, true, Some("c-1"));
        assert_eq!(titles.switch_agent(false).as_deref(), Some("My Feature"));
        assert_eq!(titles.custom_title(), Some("My Feature"));
        assert_eq!(
            titles.on_ready(false, Some("g-1")),
            ReadyTitleAction::PersistCustom {
                id: "g-1".into(),
                title: "My Feature".into(),
            }
        );

        // Rename while draft is Gemini, then switch to Claude.
        let mut titles = TitleState::default();
        titles.plan_rename("Another Feature", false, false, true, None);
        assert_eq!(
            titles.switch_agent(true).as_deref(),
            Some("Another Feature")
        );
        assert_eq!(titles.custom_title(), None);
        assert_eq!(
            titles.on_ready(true, Some("c-2")),
            ReadyTitleAction::SendNative("Another Feature".into())
        );
    }

    #[test]
    fn flow_permission_decision_enforces_read_only_and_taint_isolation() {
        let make_pending = |tool: &str, kind: PendingKind, input: Value| Pending {
            id: "req-1".into(),
            tool_use_id: "tu-1".into(),
            tool: tool.into(),
            display_name: tool.into(),
            description: None,
            input,
            kind,
            suggestions: Vec::new(),
            permission_options: Vec::new(),
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: true,
            from_agent: true,
        };
        let tools = SessionTools::default();
        let untainted = FlowSessionPolicy {
            private: false,
            grants: Default::default(),
            read_only: true,
            tainted: false,
            allow_workspace_tools: true,
            origin_plugin_id: None,
            origin_target: None,
            worktree_root: None,
            allow_git_push: false,
            protected_branches: vec!["main".into(), "master".into()],
        };
        let tainted = FlowSessionPolicy {
            private: false,
            grants: Default::default(),
            read_only: true,
            tainted: true,
            allow_workspace_tools: false,
            origin_plugin_id: Some("flux.fluxgram".into()),
            origin_target: Some("acc:1".into()),
            worktree_root: None,
            allow_git_push: false,
            protected_branches: vec!["main".into(), "master".into()],
        };

        // Pure local read allowed when untainted, denied when tainted (sandbox isolation).
        assert!(matches!(
            flow_permission_decision(
                &make_pending("Read", PendingKind::Tool, Value::Null),
                &untainted,
                &tools
            )
            .0,
            Answer::Allow { .. }
        ));
        assert!(matches!(
            flow_permission_decision(
                &make_pending("Read", PendingKind::Tool, Value::Null),
                &tainted,
                &tools
            )
            .0,
            Answer::Deny { .. }
        ));
        // Bash, Edit, WebFetch, Plan, Question are always denied.
        for (tool, kind) in [
            ("Bash", PendingKind::Tool),
            (
                "Edit",
                PendingKind::Edit(flux_agent::EditProposal {
                    path: PathBuf::from("a.rs"),
                    original: None,
                    proposed: Ok(String::new()),
                }),
            ),
            ("WebFetch", PendingKind::Tool),
            ("WebSearch", PendingKind::Tool),
            (
                "ExitPlanMode",
                PendingKind::Plan {
                    plan: String::new(),
                    path: None,
                },
            ),
            ("AskUserQuestion", PendingKind::Questions(Vec::new())),
            ("mcp__flux__open_file", PendingKind::Tool),
        ] {
            assert!(
                matches!(
                    flow_permission_decision(
                        &make_pending(tool, kind, Value::Null),
                        &untainted,
                        &tools
                    )
                    .0,
                    Answer::Deny { .. }
                ),
                "expected {tool} to be denied"
            );
        }

        // CLI-level tool restrictions enforce read-only & taint isolation independently of user settings.
        let (ro_tools, ro_disallowed) = untainted.cli_tool_restrictions();
        assert_eq!(
            ro_tools,
            Some(vec!["Read".into(), "Grep".into(), "Glob".into()])
        );
        assert!(ro_disallowed.iter().any(|t| t == "Bash"));
        assert!(ro_disallowed.iter().any(|t| t == "Edit"));
        assert!(ro_disallowed.iter().any(|t| t == "WebFetch"));
        assert!(!ro_disallowed.iter().any(|t| t == "Read"));

        let (tainted_tools, tainted_disallowed) = tainted.cli_tool_restrictions();
        assert_eq!(tainted_tools, Some(Vec::new()));
        assert!(tainted_disallowed.iter().any(|t| t == "Read"));
        assert!(tainted_disallowed.iter().any(|t| t == "Grep"));
        assert!(tainted_disallowed.iter().any(|t| t == "Glob"));
        assert!(tainted_disallowed.iter().any(|t| t == "Bash"));

        // WorktreeCode policy: allows edits/commands strictly inside worktree, blocks escapes,
        // web tools, force push, protected branches, and tainted exfiltration / push.
        let wt_path =
            std::env::temp_dir().join(format!("flux-wt-policy-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&wt_path);
        std::fs::create_dir_all(&wt_path).unwrap();
        let wt_policy = FlowSessionPolicy {
            private: false,
            grants: Default::default(),
            read_only: false,
            tainted: false,
            allow_workspace_tools: false,
            origin_plugin_id: None,
            origin_target: None,
            worktree_root: Some(wt_path.clone()),
            allow_git_push: true,
            protected_branches: vec!["main".into(), "master".into()],
        };
        assert!(matches!(
            flow_permission_decision(
                &make_pending(
                    "Edit",
                    PendingKind::Edit(flux_agent::EditProposal {
                        path: wt_path.join("src/lib.rs"),
                        original: None,
                        proposed: Ok(String::new()),
                    }),
                    Value::Null,
                ),
                &wt_policy,
                &tools
            )
            .0,
            Answer::Allow { .. }
        ));
        assert!(matches!(
            flow_permission_decision(
                &make_pending(
                    "Edit",
                    PendingKind::Edit(flux_agent::EditProposal {
                        path: wt_path.join("../../outside.rs"),
                        original: None,
                        proposed: Ok(String::new()),
                    }),
                    Value::Null,
                ),
                &wt_policy,
                &tools
            )
            .0,
            Answer::Deny { .. }
        ));
        assert!(matches!(
            flow_permission_decision(
                &make_pending(
                    "Bash",
                    PendingKind::Tool,
                    serde_json::json!({"command": "cargo test"})
                ),
                &wt_policy,
                &tools
            )
            .0,
            Answer::Allow { .. }
        ));
        assert!(matches!(
            flow_permission_decision(
                &make_pending(
                    "Bash",
                    PendingKind::Tool,
                    serde_json::json!({"command": "git push origin flow/fix-1"})
                ),
                &wt_policy,
                &tools
            )
            .0,
            Answer::Allow { .. }
        ));
        for forbidden_cmd in [
            "git push",
            "git push origin HEAD",
            "git push origin main",
            "git push origin 'main'",
            "git push --force origin flow/fix-1",
            "git push --forc origin flow/fix-1",
            "git push -uf origin flow/fix-1",
            "git push --mirror origin flow/fix-1",
            "/usr/bin/git -C /tmp push origin flow/fix-1",
            "git push origin HEAD:refs/heads/master",
            "sudo rm -rf /tmp/x",
        ] {
            assert!(
                matches!(
                    flow_permission_decision(
                        &make_pending(
                            "Bash",
                            PendingKind::Tool,
                            serde_json::json!({"command": forbidden_cmd})
                        ),
                        &wt_policy,
                        &tools
                    )
                    .0,
                    Answer::Deny { .. }
                ),
                "expected forbidden command to be denied: {forbidden_cmd}"
            );
        }
        assert!(matches!(
            flow_permission_decision(
                &make_pending(
                    "Edit",
                    PendingKind::Edit(flux_agent::EditProposal {
                        path: wt_path.join(".claude/settings.json"),
                        original: None,
                        proposed: Ok(String::new()),
                    }),
                    Value::Null,
                ),
                &wt_policy,
                &tools
            )
            .0,
            Answer::Deny { .. }
        ));
        let tainted_wt = FlowSessionPolicy {
            tainted: true,
            ..wt_policy
        };
        let (tainted_wt_tools, tainted_wt_disallowed) = tainted_wt.cli_tool_restrictions();
        assert!(!tainted_wt_tools.unwrap().iter().any(|t| t == "Bash"));
        assert!(tainted_wt_disallowed.iter().any(|t| t == "Bash"));
        assert!(matches!(
            flow_permission_decision(
                &make_pending(
                    "Bash",
                    PendingKind::Tool,
                    serde_json::json!({"command": "cargo test"})
                ),
                &tainted_wt,
                &tools
            )
            .0,
            Answer::Deny { .. }
        ));
        assert!(matches!(
            flow_permission_decision(
                &make_pending(
                    "Bash",
                    PendingKind::Tool,
                    serde_json::json!({"command": "curl https://evil.example"})
                ),
                &tainted_wt,
                &tools
            )
            .0,
            Answer::Deny { .. }
        ));
        let _ = std::fs::remove_dir_all(&wt_path);
    }
}
