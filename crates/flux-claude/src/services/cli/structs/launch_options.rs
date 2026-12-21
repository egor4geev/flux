use std::path::PathBuf;

use crate::types::{Effort, PermissionMode};

/// How a session starts.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LaunchOptions {
    /// The project root: Claude works there.
    pub cwd: PathBuf,
    /// An alias ("opus") or a model id; `None` — the account's default.
    pub model: Option<String>,
    pub permission_mode: Option<PermissionMode>,
    pub effort: Option<Effort>,
    /// Continue a saved session by its id.
    pub resume: Option<String>,
    /// With `resume`: only the conversation up to this entry (`--resume-session-at`, a uuid of the
    /// transcript's chain) — a message edited and sent again continues from just before the old
    /// one (part 10.2).
    pub resume_at: Option<String>,
    /// The id of a new session (a UUID); `None` — the CLI makes one.
    pub session_id: Option<String>,
    /// More arguments the user gave in the settings.
    pub extra_args: Vec<String>,
    /// Additional environment variables (e.g. resolved proxy vars).
    pub extra_env: Vec<(String, String)>,
    /// When true (automated flow runs), never appends `--allow-dangerously-skip-permissions`.
    pub disallow_skip_permissions: bool,
    /// Optional explicit built-in tool allow-list (`Some(vec![])` -> `--tools=`).
    pub builtin_tools: Option<Vec<String>>,
    /// Built-in tool names denied at the CLI level (`--disallowedTools=...`).
    pub disallowed_tools: Vec<String>,
    /// A file whose text is appended to the system prompt (`--append-system-prompt-file`).
    pub append_system_prompt_file: Option<PathBuf>,
    /// Write no transcript (`--no-session-persistence`): an automation's private step.
    pub no_session_persistence: bool,
}
