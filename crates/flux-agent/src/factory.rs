//! The multi-agent factory contract: [`AgentFactory`], [`AgentConnection`], [`AgentRegistry`],
//! and [`AgentEvent`].
//!
//! Adding a new agent to Flux means implementing [`AgentFactory`] and [`AgentConnection`] and
//! registering the factory in [`AgentRegistry`]. Windows, settings, commit panel, and the remote
//! plugin hub stay unchanged.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::SystemTime;

use futures::channel::mpsc::UnboundedReceiver;
use serde_json::Value;

use crate::config::{AgentSettings, SettingField};
use crate::mcp::{ToolOutput, ToolSpec};
use crate::region::RouteKey;
use crate::session::{
    Activity, Answer, Notice, Pending, SavedSession, Session, TaskItem, TaskProgress, TaskStatus,
    ToolCall, ToolResult, ToolState, TurnSummary,
};
use crate::types::{
    AgentDescriptor, AgentId, BackgroundTask, Capabilities, ContextUsage, EffortOption,
    ImageAttachment, MessageLifecycle, ModeOption, ModelOption, RateLimits, SessionCatalog,
    SlashCommand, UserInput,
};

/// Errors returned by [`AgentFactory`] and [`AgentConnection`] operations.
#[derive(Debug)]
pub enum AgentError {
    /// The agent executable could not be found.
    NotInstalled,
    /// The user is not signed in to this agent.
    AuthRequired,
    /// The agent does not support this operation.
    Unsupported(&'static str),
    /// An operation was cancelled by a stop flag (e.g. country guard blocked the agent).
    Stopped,
    /// The agent did not respond within the timeout.
    Timeout(String),
    Io(io::Error),
    Protocol(String),
    Other(String),
}

impl fmt::Display for AgentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AgentError::NotInstalled => f.write_str("Agent CLI is not installed."),
            AgentError::AuthRequired => f.write_str("Sign in is required."),
            AgentError::Unsupported(what) => write!(f, "Not supported by this agent: {what}."),
            AgentError::Stopped => f.write_str("Stopped."),
            AgentError::Timeout(msg) | AgentError::Protocol(msg) | AgentError::Other(msg) => {
                f.write_str(msg)
            }
            AgentError::Io(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for AgentError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AgentError::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for AgentError {
    fn from(err: io::Error) -> Self {
        AgentError::Io(err)
    }
}

/// An authentication method advertised by an agent (e.g. ACP `authMethods`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthMethod {
    pub id: String,
    pub name: String,
    pub description: String,
}

/// Result of [`AgentFactory::probe`] for an agent on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentStatus {
    /// CLI executable not found.
    Missing,
    /// CLI found, but user is not authenticated.
    SignedOut {
        executable: PathBuf,
        version: Option<String>,
        auth_methods: Vec<AuthMethod>,
    },
    /// Ready to start sessions.
    Ready {
        executable: PathBuf,
        version: String,
        account: Option<String>,
        tier: Option<String>,
        models: Vec<ModelOption>,
        modes: Vec<ModeOption>,
        efforts: Vec<EffortOption>,
    },
    /// Installed, but missing a runtime prerequisite (e.g. Git Bash for Claude on Windows).
    NeedsDependency {
        executable: PathBuf,
        message: String,
    },
    /// Executable found, but failed to answer or returned unexpected output.
    Failed(String),
}

impl AgentStatus {
    pub fn is_ready(&self) -> bool {
        matches!(self, AgentStatus::Ready { .. })
    }

    pub fn executable(&self) -> Option<&Path> {
        match self {
            AgentStatus::SignedOut { executable, .. }
            | AgentStatus::Ready { executable, .. }
            | AgentStatus::NeedsDependency { executable, .. } => Some(executable.as_path()),
            AgentStatus::Missing | AgentStatus::Failed(_) => None,
        }
    }
}

/// A command to run inside Flux's integrated terminal (login, logout, or "Open in Terminal").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

/// Parameters for starting or resuming a live session via [`AgentFactory::start_session`].
#[derive(Debug, Clone, Default)]
pub struct SessionStartOptions {
    pub cwd: PathBuf,
    /// Existing session ID to resume, or pre-allocated ID for a new session (Claude `--session-id`).
    pub session_id: Option<String>,
    /// Resume an existing session (`true`) vs start a new one (`false`).
    pub resume: bool,
    /// Branch into a new session from `session_id` (when supported).
    pub fork: bool,
    /// Resume from a specific message UUID (Claude's edit-and-resend).
    pub resume_at: Option<String>,
    /// Initial model override; `None` falls back to `settings.model` or the agent's default.
    pub model: Option<String>,
    /// Initial effort / thinking level override.
    pub effort: Option<String>,
    /// Initial mode ID override.
    pub mode: Option<String>,
    pub additional_dirs: Vec<PathBuf>,
    /// Flux and plugin tools to expose over MCP (empty disables the Flux MCP server).
    pub mcp_tools: Vec<ToolSpec>,
    /// Whether the post-edit hook should pause and emit [`AgentEvent::EditHook`] for LSP
    /// diagnostics.
    pub report_edit_problems: bool,
    pub settings: AgentSettings,
    /// Additional environment variables (e.g. resolved proxy vars).
    pub extra_env: Vec<(String, String)>,
    /// When true (automated flow runs), strips user-configured `extra_args` and bypass flags so
    /// user settings cannot override Flux's sandbox or permission policy.
    pub strip_user_extra_args: bool,
    /// Optional explicit allow-list of built-in CLI tools (`Some(vec![])` disables all built-in
    /// tools, leaving only MCP tools; `None` uses the agent's default built-in tool set).
    pub builtin_tools: Option<Vec<String>>,
    /// Built-in CLI tool names explicitly denied at the process level (e.g. `--disallowedTools`).
    pub disallowed_tools: Vec<String>,
    /// Instructions appended to the agent's system prompt (never shown as a message): Claude —
    /// `--append-system-prompt-file`, ACP — `session/new` `_meta` (new sessions only).
    pub system_prompt_append: Option<String>,
    /// Save nothing of the conversation to disk (an automation's private step): Claude —
    /// `--no-session-persistence`, ChatGPT — an ephemeral thread with Codex's own state in a
    /// private directory removed with the session (ADR-046). Only for a factory whose
    /// [`AgentFactory::supports_ephemeral_sessions`]; others refuse to start.
    pub ephemeral: bool,
}

/// Protocol-agnostic events streamed from an [`AgentConnection`] to the session model and host.
#[derive(Debug, Clone, PartialEq)]
pub enum AgentEvent {
    /// Session handshake completed; initial session metadata and option lists are known.
    Ready {
        session_id: Option<String>,
        version: Option<String>,
        account: Option<String>,
        tier: Option<String>,
        models: Vec<ModelOption>,
        modes: Vec<ModeOption>,
        efforts: Vec<EffortOption>,
        current_model: Option<String>,
        current_mode: Option<String>,
        current_effort: Option<String>,
        commands: Vec<SlashCommand>,
    },
    /// Runtime session metadata announced by the agent (e.g. Claude `system/init` on first turn).
    SessionInit {
        session_id: Option<String>,
        model: Option<String>,
        mode: Option<String>,
        effort: Option<String>,
        version: Option<String>,
        tools: Vec<String>,
        terminal_commands: Vec<String>,
        mcp_servers: Vec<(String, String)>,
    },
    /// A new assistant message is starting: any previously open streaming blocks finish.
    MessageStart,
    /// Replayed user message (e.g. during ACP `session/load`).
    UserReplay {
        uuid: Option<String>,
        text: String,
        images: Vec<ImageAttachment>,
        at: Option<SystemTime>,
    },
    /// Lifecycle update for a queued/sent user message.
    UserLifecycle {
        uuid: String,
        state: MessageLifecycle,
    },
    /// Streamed assistant text block started.
    TextStart,
    /// Streamed assistant text chunk.
    TextDelta(String),
    /// Finalized assistant text block (replaces active stream, or appends in `parent`).
    TextCommit {
        text: String,
        parent: Option<String>,
    },
    /// Drops the currently streaming text block (e.g. replaced by an error notice).
    DropStreamedText,
    /// Streamed assistant thinking block started (continues immediately preceding thinking entry).
    ThinkingStart,
    /// Streamed assistant thinking / reasoning chunk.
    ThinkingDelta { text: String, tokens: Option<u64> },
    /// Updated thinking token count for the active thinking block.
    ThinkingTokens(u64),
    /// Finalized assistant thinking block (replaces active stream, or merges into preceding
    /// thinking entry in `parent`).
    ThinkingCommit {
        text: String,
        parent: Option<String>,
    },
    /// Marks any open streaming blocks/tools as finished (e.g. aborted assistant message).
    FinishStreaming,
    /// A tool call started.
    ToolStart {
        tool_use_id: String,
        parent: Option<String>,
        name: String,
        input: Value,
        call: ToolCall,
        state: ToolState,
        activity_label: Option<String>,
    },
    /// Status, input, result, or progress update for an existing tool call.
    ToolUpdate {
        tool_use_id: String,
        state: Option<ToolState>,
        input: Option<Value>,
        call: Option<ToolCall>,
        result: Option<ToolResult>,
        task: Option<TaskProgress>,
    },
    /// Live progress update for a subagent or background tool call (also links `task_id` to
    /// `tool_use_id` for `stop_task`).
    ToolTaskProgress {
        task_id: String,
        tool_use_id: Option<String>,
        progress: TaskProgress,
    },
    /// Blocking interaction waiting for the user (permission, edit, question, plan approval).
    PendingRequest(Pending),
    /// A previously added pending request was cancelled or resolved server-side.
    PendingResolved {
        request_id: String,
        interrupted: bool,
    },
    /// Full replacement of the agent's task checklist.
    TasksUpdated(Vec<TaskItem>),
    /// Incremental addition of one task item.
    TaskCreated(TaskItem),
    /// Incremental update or deletion of one task item.
    TaskUpdated {
        id: String,
        status: Option<TaskStatus>,
        deleted: bool,
        subject: Option<String>,
        active_form: Option<String>,
    },
    /// Full replacement of background tasks.
    BackgroundTasksUpdated(Vec<BackgroundTask>),
    /// Session activity or working state updated.
    Working(Activity),
    /// Waiting for user action (explicit session state transition).
    WaitingForUser,
    /// Updated context window usage.
    ContextUpdated(ContextUsage),
    /// Updated subscription rate limits.
    LimitsUpdated(RateLimits),
    /// Updated session title.
    TitleUpdated(String),
    /// Dynamic update to available or active model / mode / effort configuration.
    ConfigUpdated {
        models: Option<Vec<ModelOption>>,
        modes: Option<Vec<ModeOption>>,
        efforts: Option<Vec<EffortOption>>,
        current_model: Option<String>,
        current_mode: Option<String>,
        current_effort: Option<String>,
    },
    /// Updated list of slash commands and skills.
    CommandsUpdated(Vec<SlashCommand>),
    /// Informational, warning, error, or interruption notice.
    Notice(Notice),
    /// Active turn was interrupted by the user: stops streams, marks running tools interrupted,
    /// appends `Notice::Interrupted`.
    Interrupted,
    /// One turn completed.
    TurnFinished(TurnSummary),
    /// No turns or background tasks remain active.
    Idle,
    /// Agent invoked a Flux or plugin MCP tool; reply via [`AgentConnection::answer_tool`].
    McpToolCall {
        request_id: String,
        tool: String,
        arguments: Value,
        tool_use_id: Option<String>,
    },
    /// A previously emitted [`AgentEvent::McpToolCall`] was cancelled by the agent.
    McpCallCancelled { request_id: String },
    /// Post-edit hook asking for new LSP diagnostics on `path`; reply via
    /// [`AgentConnection::answer_edit_hook`].
    EditHook { request_id: String, path: PathBuf },
    /// Underlying agent process exited.
    Exited {
        code: Option<i32>,
        stderr: Vec<String>,
    },
}

/// Live connection to one running agent session.
///
/// Implementations own the underlying child process and I/O threads (no async runtime required)
/// and push [`AgentEvent`]s through the receiver returned by [`AgentFactory::start_session`].
pub trait AgentConnection: Send {
    fn agent_id(&self) -> &AgentId;

    /// OS process ID of the agent child process, if any (used for diagnostics and force-stop).
    fn pid(&self) -> Option<u32>;

    /// Sends a user message (text and/or image attachments). Returns the message UUID when the
    /// agent tracks individual user messages (used for queue lifecycle and edit-and-resend).
    fn send(&self, input: UserInput) -> Result<Option<String>, AgentError>;

    /// Delivers `!` shell command output as quiet context without starting a turn (when `answer`
    /// is `false`) or asks the agent to respond to it (when `answer` is `true`).
    /// Agents where `Capabilities::shell_context_without_turn` is false return
    /// [`AgentError::Unsupported`].
    fn send_shell_context(
        &self,
        _command: &str,
        _stdout: &str,
        _stderr: &str,
        _exit_code: Option<i32>,
        _answer: bool,
    ) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("shell_context_without_turn"))
    }

    /// Stops the active turn without tearing down the session.
    fn interrupt(&self) -> Result<(), AgentError>;

    /// Cancels a queued user message by its UUID (returned from [`Self::send`]).
    fn cancel_queued(&self, _uuid: &str) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("cancel_queued"))
    }

    /// Answers a [`Pending`] request previously delivered via [`AgentEvent::PendingRequest`].
    fn answer(&self, request_id: &str, answer: Answer) -> Result<(), AgentError>;

    /// Answers a Flux/plugin MCP tool call delivered via [`AgentEvent::McpToolCall`].
    fn answer_tool(&self, _request_id: &str, _output: ToolOutput) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("mcp_tools"))
    }

    /// Answers a post-edit LSP diagnostics hook delivered via [`AgentEvent::EditHook`].
    fn answer_edit_hook(
        &self,
        _request_id: &str,
        _diagnostics: Option<String>,
    ) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("post_edit_diagnostics_hook"))
    }

    fn set_mode(&self, mode_id: &str) -> Result<(), AgentError>;

    /// Selects a model (`None` resets to the account/agent default).
    fn set_model(&self, model_id: Option<&str>) -> Result<(), AgentError>;

    /// Selects a thinking/effort level (`None` resets to the model default).
    fn set_effort(&self, _effort_id: Option<&str>) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("effort"))
    }

    fn rename(&self, _title: &str) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("rename_session"))
    }

    /// Stops a running background command or subagent task.
    fn stop_task(&self, _task_id: &str) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("background_tasks"))
    }

    /// Triggers an asynchronous refresh of context window usage, if supported.
    fn refresh_context(&self) -> Result<(), AgentError> {
        Ok(())
    }

    /// Triggers an asynchronous refresh of subscription limits if supported on a live session.
    fn fetch_limits(&self) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("rate_limits"))
    }

    /// Gracefully closes the session and stops its background process.
    fn close(&self);

    /// Immediately terminates the session process (e.g. country guard block). Defaults to
    /// [`Self::close`].
    fn kill(&self) {
        self.close();
    }
}

/// Factory for one agent integration (e.g. Claude Code, Google Gemini via `agy acp`).
///
/// Blocking methods (`probe`, `list_sessions`, `load_session`, `delete_session`, `ask`,
/// `fetch_limits`, `message_parent`) are called on background threads by Flux.
pub trait AgentFactory: Send + Sync {
    /// Static metadata (ID, names, icon, brand color, install commands, process names).
    fn descriptor(&self) -> &AgentDescriptor;

    /// Feature matrix supported by this agent.
    fn capabilities(&self) -> &Capabilities;

    /// Agent-specific settings rendered in Settings -> Agents -> `<Agent>`.
    fn settings_schema(&self) -> &[SettingField];

    /// Default modes known statically for this agent before a session handshake arrives.
    fn default_modes(&self) -> Vec<ModeOption> {
        Vec::new()
    }

    /// Default effort levels known statically for this agent.
    fn default_efforts(&self) -> Vec<EffortOption> {
        Vec::new()
    }

    /// Allocates a client-side session ID before spawning a new session when supported (e.g.
    /// Claude's `--session-id <uuid>` so remote plugins can address the session before turn 1).
    fn new_session_id(&self) -> Option<String> {
        None
    }

    /// Whether a session can run without saving its conversation to disk
    /// ([`SessionStartOptions::ephemeral`]).
    fn supports_ephemeral_sessions(&self) -> bool {
        false
    }

    /// Whether this agent is allowed to run private/hidden-chat automation steps.
    ///
    /// Defaults to `true`. Agents whose CLI may persist private artifacts outside deleted sessions
    /// (ADR-046: Codex did until hidden sessions got a private state directory) override this to
    /// `false`.
    fn supports_private_sessions(&self) -> bool {
        true
    }

    /// Preferred shell executable for `!` commands run in this agent's sessions (`None` uses the
    /// platform default [`crate::shell::user_shell`]).
    fn shell_program(&self) -> Option<String> {
        None
    }

    /// Checks whether the CLI is installed, its version, authentication state, and available
    /// models/modes.
    fn probe(&self, settings: &AgentSettings) -> AgentStatus;

    /// The models and slash commands a new session in `cwd` will offer, asked of the CLI without
    /// starting a conversation: a draft shows them before its process starts. `None` — the agent
    /// can't tell without one (ACP lists its commands only after `session/new`, which saves a
    /// conversation). Blocks: call it off the UI thread.
    fn session_catalog(&self, _settings: &AgentSettings, _cwd: &Path) -> Option<SessionCatalog> {
        None
    }

    /// Resolves the effective outbound network route used by this agent (combining
    /// `settings.proxy` with any CLI-specific proxy config and system environment).
    fn effective_route(&self, settings: &AgentSettings) -> RouteKey;

    /// Command to run in Flux's terminal to sign in, if supported.
    fn login_command(&self, settings: &AgentSettings) -> Option<TerminalCommand>;

    /// Signs out of the agent account, if supported.
    fn logout(&self, _settings: &AgentSettings) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("logout"))
    }

    /// Command to reopen `session_id` (or start a fresh interactive session when `None`) in Flux's
    /// integrated terminal, if supported.
    fn terminal_resume_command(
        &self,
        _settings: &AgentSettings,
        _cwd: &Path,
        _session_id: Option<&str>,
    ) -> Option<TerminalCommand> {
        None
    }

    /// Starts or resumes a live session, returning the connection handle and its event stream.
    fn start_session(
        &self,
        options: SessionStartOptions,
    ) -> Result<(Box<dyn AgentConnection>, UnboundedReceiver<AgentEvent>), AgentError>;

    /// Lists saved sessions for `cwd`, most recent first.
    fn list_sessions(
        &self,
        _settings: &AgentSettings,
        _cwd: &Path,
    ) -> Result<Vec<SavedSession>, AgentError> {
        Ok(Vec::new())
    }

    /// Loads a saved session's transcript into a [`Session`] without starting a turn.
    fn load_session(
        &self,
        _settings: &AgentSettings,
        _cwd: &Path,
        _session_id: &str,
    ) -> Result<Session, AgentError> {
        Err(AgentError::Unsupported("history"))
    }

    /// Deletes a saved session from the agent's storage.
    fn delete_session(
        &self,
        _settings: &AgentSettings,
        _cwd: &Path,
        _session_id: &str,
    ) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("delete_session"))
    }

    /// Looks up the parent entry UUID of `message_uuid` in a saved session for edit-and-resend:
    /// `Ok(Some(Some(parent)))` — resume at `parent`, `Ok(Some(None))` — message opened the
    /// conversation, `Ok(None)` — message not found in the saved record.
    fn message_parent(
        &self,
        _settings: &AgentSettings,
        _cwd: &Path,
        _session_id: &str,
        _message_uuid: &str,
    ) -> Result<Option<Option<String>>, AgentError> {
        Err(AgentError::Unsupported("edit_and_resend"))
    }

    /// One-shot prompt with no tools and no persisted history (e.g. commit message generation).
    /// When `model` is `None`, the factory picks its fast model suitable for short utility prompts.
    /// Must terminate promptly when `stop` becomes `true`.
    fn ask(
        &self,
        _settings: &AgentSettings,
        _cwd: &Path,
        _prompt: &str,
        _model: Option<&str>,
        _stop: &AtomicBool,
    ) -> Result<String, AgentError> {
        Err(AgentError::Unsupported("one_shot_ask"))
    }

    /// Standalone subscription quota check without an active session (e.g. `/usage` in remote bot
    /// or console refresh).
    fn fetch_limits(&self, _settings: &AgentSettings) -> Result<Option<RateLimits>, AgentError> {
        Ok(None)
    }
}

/// Ordered registry of all agent factories available in Flux.
#[derive(Default, Clone)]
pub struct AgentRegistry {
    factories: Vec<Arc<dyn AgentFactory>>,
}

impl AgentRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a factory, replacing any existing entry with the same [`AgentId`].
    pub fn register(&mut self, factory: Arc<dyn AgentFactory>) {
        let id = &factory.descriptor().id;
        if let Some(slot) = self
            .factories
            .iter_mut()
            .find(|existing| &existing.descriptor().id == id)
        {
            *slot = factory;
        } else {
            self.factories.push(factory);
        }
    }

    pub fn get(&self, id: &str) -> Option<&Arc<dyn AgentFactory>> {
        self.factories
            .iter()
            .find(|factory| factory.descriptor().id.as_str() == id)
    }

    pub fn all(&self) -> &[Arc<dyn AgentFactory>] {
        &self.factories
    }

    pub fn is_empty(&self) -> bool {
        self.factories.is_empty()
    }

    /// Returns the preferred default agent factory if registered, otherwise the first registered
    /// factory.
    pub fn default_factory(&self, preferred: Option<&str>) -> Option<&Arc<dyn AgentFactory>> {
        preferred
            .and_then(|id| self.get(id))
            .or_else(|| self.factories.first())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::AgentIcon;

    struct DummyFactory {
        desc: AgentDescriptor,
        caps: Capabilities,
    }

    impl DummyFactory {
        fn new(id: &str, name: &str) -> Self {
            Self {
                desc: AgentDescriptor {
                    id: AgentId::from(id),
                    name: name.into(),
                    full_name: name.into(),
                    cli_label: format!("{name} CLI"),
                    icon: AgentIcon::Custom(id.into()),
                    brand_color: 0x4E8CF7,
                    process_names: vec![id.into()],
                    default_blocked_countries: vec!["RU".into()],
                    install_commands: vec![],
                    docs_url: None,
                },
                caps: Capabilities::default(),
            }
        }
    }

    impl AgentFactory for DummyFactory {
        fn descriptor(&self) -> &AgentDescriptor {
            &self.desc
        }

        fn capabilities(&self) -> &Capabilities {
            &self.caps
        }

        fn settings_schema(&self) -> &[SettingField] {
            &[]
        }

        fn probe(&self, _settings: &AgentSettings) -> AgentStatus {
            AgentStatus::Missing
        }

        fn effective_route(&self, settings: &AgentSettings) -> RouteKey {
            RouteKey::resolve(&settings.proxy, None)
        }

        fn login_command(&self, _settings: &AgentSettings) -> Option<TerminalCommand> {
            None
        }

        fn start_session(
            &self,
            _options: SessionStartOptions,
        ) -> Result<(Box<dyn AgentConnection>, UnboundedReceiver<AgentEvent>), AgentError> {
            Err(AgentError::NotInstalled)
        }
    }

    #[test]
    fn registry_preserves_order_and_resolves_default() {
        let mut reg = AgentRegistry::new();
        reg.register(Arc::new(DummyFactory::new("claude", "Claude")));
        reg.register(Arc::new(DummyFactory::new("gemini", "Gemini")));

        assert_eq!(reg.all().len(), 2);
        assert_eq!(
            reg.default_factory(None).unwrap().descriptor().id.as_str(),
            "claude"
        );
        assert_eq!(
            reg.default_factory(Some("gemini"))
                .unwrap()
                .descriptor()
                .id
                .as_str(),
            "gemini"
        );
        assert_eq!(
            reg.default_factory(Some("unknown"))
                .unwrap()
                .descriptor()
                .id
                .as_str(),
            "claude"
        );
    }
}
