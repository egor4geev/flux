//! The `system` frames of the CLI.

use serde_json::Value;

use crate::protocol::{Init, SessionState, TaskEvent};
use crate::{BackgroundTask, PermissionMode, SlashCommand};

/// `system` frames.
#[derive(Debug, Clone, PartialEq)]
pub enum System {
    /// At the start of every turn: the model, the mode, tools, commands.
    Init(Init),
    /// "requesting" before an API call, "compacting"; a changed permission mode.
    Status {
        status: Option<String>,
        permission_mode: Option<PermissionMode>,
    },
    /// Idle, running, waiting for the user (needs `CLAUDE_CODE_SDK_READS_SESSION_STATE=1`). Idle is
    /// the real "done": a background task that finishes starts a turn by itself.
    State(SessionState),
    /// A live estimate of hidden thinking, in tokens.
    ThinkingTokens(u64),
    /// The conversation was compacted.
    Compacted {
        /// "manual" (`/compact`) or "auto".
        trigger: String,
        pre_tokens: Option<u64>,
        post_tokens: Option<u64>,
    },
    /// A subagent or a background command: started, progress, a status change, the end.
    Task(TaskEvent),
    /// The whole live set of background tasks (replaces the previous one).
    BackgroundTasks(Vec<BackgroundTask>),
    /// A call refused without asking (the mode, a rule).
    PermissionDenied {
        tool_use_id: String,
        tool_name: String,
        message: String,
    },
    /// The session's title, made up by the CLI or set by `rename_session`.
    Title(String),
    /// The slash commands changed (replaces the previous list).
    Commands(Vec<SlashCommand>),
    /// The API call failed and is retried.
    ApiRetry {
        attempt: u32,
        max_retries: u32,
        delay_ms: u64,
        error: Option<String>,
    },
    /// A message of the CLI for the user (`notification`, `informational`).
    Notice {
        level: String,
        text: String,
    },
    Other {
        subtype: String,
        raw: Value,
    },
}
