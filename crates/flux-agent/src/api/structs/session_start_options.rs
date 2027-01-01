use std::path::PathBuf;

use crate::{AgentSettings, ToolSpec};

/// Parameters for starting or resuming a live session via [`AgentFactory::start_session`].
///
/// [`AgentFactory::start_session`]: crate::AgentFactory::start_session
#[derive(Debug, Clone, Default)]
pub struct SessionStartOptions {
    pub cwd: PathBuf,
    /// Existing session ID to resume, or pre-allocated ID for a new session (Claude `--session-id`).
    pub session_id: Option<String>,
    /// Resume an existing session (`true`) vs start a new one (`false`).
    pub resume: bool,
    /// The agent may have saved nothing of the session to resume: none of its turns has finished.
    /// When it can't be resumed, a new one starts for the message that waits.
    pub may_be_unsaved: bool,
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
    ///
    /// [`AgentEvent::EditHook`]: crate::AgentEvent::EditHook
    pub report_edit_problems: bool,
    pub settings: AgentSettings,
    /// Additional environment variables (e.g. resolved proxy vars).
    pub extra_env: Vec<(String, String)>,
    /// When true (automated flow runs), strips user-configured `extra_args` and bypass flags so
    /// user settings cannot override Flux's sandbox or permission policy.
    pub strip_user_extra_args: bool,
    /// Nobody answers what the agent asks for: Flux refuses it (a child that may only read). ChatGPT
    /// then reads in its sandbox unasked, where its plan mode asks about every command.
    pub approvals_refused: bool,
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
    ///
    /// [`AgentFactory::supports_ephemeral_sessions`]: crate::AgentFactory::supports_ephemeral_sessions
    pub ephemeral: bool,
}
