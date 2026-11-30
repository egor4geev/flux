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

use futures::channel::mpsc::UnboundedReceiver;
use serde_json::Value;

use crate::config::{AgentSettings, SettingField};
use crate::mcp::{ToolOutput, ToolSpec};
use crate::region::RouteKey;
use crate::session::{
    Answer, Notice, Pending, SavedSession, Session, TaskItem, TaskProgress, ToolCall, ToolResult,
    ToolState, TurnSummary,
};
use crate::types::{
    AgentDescriptor, AgentId, BackgroundTask, Capabilities, ContextUsage, EffortOption,
    ImageAttachment, ModeOption, ModelOption, RateLimits, SlashCommand, UserInput,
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
#[derive(Debug, Clone)]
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
    /// Flux and plugin tools to expose over MCP when enabled.
    pub mcp_tools: Vec<ToolSpec>,
    pub settings: AgentSettings,
    /// Additional environment variables (e.g. resolved proxy vars).
    pub extra_env: Vec<(String, String)>,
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
    },
    /// Replayed user message (e.g. during ACP `session/load`).
    UserReplay {
        text: String,
        images: Vec<ImageAttachment>,
    },
    /// Streamed assistant text chunk.
    TextDelta(String),
    /// Streamed assistant thinking / reasoning chunk.
    ThinkingDelta { text: String, tokens: Option<u64> },
    /// A tool call started.
    ToolStart {
        tool_use_id: String,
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
    /// Blocking interaction waiting for the user (permission, edit, question, plan approval).
    PendingRequest(Pending),
    /// A previously added pending request was cancelled or resolved server-side.
    PendingResolved { request_id: String },
    /// Full replacement of the agent's task checklist.
    TasksUpdated(Vec<TaskItem>),
    /// Full replacement of background tasks.
    BackgroundTasksUpdated(Vec<BackgroundTask>),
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

    /// Sends a user message (text and/or image attachments).
    fn send(&self, input: UserInput) -> Result<(), AgentError>;

    /// Delivers `!` shell command output as quiet context without starting a turn.
    /// Agents where `Capabilities::shell_context_without_turn` is false return
    /// [`AgentError::Unsupported`].
    fn send_shell_context(
        &self,
        _command: &str,
        _stdout: &str,
        _stderr: &str,
        _exit_code: Option<i32>,
    ) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("shell_context_without_turn"))
    }

    /// Stops the active turn without tearing down the session.
    fn interrupt(&self) -> Result<(), AgentError>;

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
    fn set_model(&self, model_id: &str) -> Result<(), AgentError>;

    fn set_effort(&self, _effort_id: &str) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("effort"))
    }

    fn rename(&self, _title: &str) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("rename_session"))
    }

    /// Triggers an asynchronous refresh of subscription limits if supported on a live session.
    fn fetch_limits(&self) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("rate_limits"))
    }

    /// Gracefully closes the session and stops its background process.
    fn close(&self);
}

/// Factory for one agent integration (e.g. Claude Code, Google Gemini via `agy acp`).
///
/// Blocking methods (`probe`, `list_sessions`, `load_session`, `delete_session`, `ask`,
/// `fetch_limits`) are called on background threads by Flux.
pub trait AgentFactory: Send + Sync {
    /// Static metadata (ID, names, icon, brand color, install commands, process names).
    fn descriptor(&self) -> &AgentDescriptor;

    /// Feature matrix supported by this agent.
    fn capabilities(&self) -> &Capabilities;

    /// Agent-specific settings rendered in Settings -> Agents -> `<Agent>`.
    fn settings_schema(&self) -> &[SettingField];

    /// Checks whether the CLI is installed, its version, authentication state, and available
    /// models/modes.
    fn probe(&self, settings: &AgentSettings) -> AgentStatus;

    /// Resolves the effective outbound network route used by this agent (combining
    /// `settings.proxy` with any CLI-specific proxy config and system environment).
    fn effective_route(&self, settings: &AgentSettings) -> RouteKey;

    /// Command to run in Flux's terminal to sign in, if supported.
    fn login_command(&self, settings: &AgentSettings) -> Option<TerminalCommand>;

    /// Signs out of the agent account, if supported.
    fn logout(&self, _settings: &AgentSettings) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("logout"))
    }

    /// Command to reopen `session_id` in Flux's integrated terminal, if supported.
    fn terminal_resume_command(
        &self,
        _settings: &AgentSettings,
        _cwd: &Path,
        _session_id: &str,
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

    /// One-shot prompt with no tools and no persisted history (e.g. commit message generation).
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
