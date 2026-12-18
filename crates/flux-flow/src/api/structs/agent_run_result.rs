use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Result returned by [`AgentRunner::run`].
///
/// [`AgentRunner::run`]: crate::AgentRunner::run
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentRunResult {
    /// Agent session identifier (for "Chat ↗" links and session reuse/reaping).
    pub session_id: String,
    /// Final assistant text reply / draft.
    pub text: String,
    /// Optional structured JSON output (e.g. classifier decision or metadata).
    #[serde(default)]
    pub structured: Value,
    /// Optional named output branch chosen by the agent (must match one of `request.branches`).
    #[serde(default)]
    pub chosen_branch: Option<String>,
    #[serde(default)]
    pub turns_used: u32,
    #[serde(default)]
    pub changed_files: Vec<String>,
    /// True if the agent read external text written by another person during this turn (e.g.
    /// Telegram chat history or Tracker comments via MCP), tainting the run & reusable session.
    #[serde(default)]
    pub read_foreign_text: bool,
    /// True if the agent directly invoked an outbound `write = true` plugin MCP tool during this
    /// turn (counted toward per-target cooldown and `max_streak` anti-loop limits).
    #[serde(default)]
    pub sent_outbound_write: bool,
    /// The folder the agent worked in, filled by the host (the run log keeps it so the step's
    /// history can be read later; agents keep transcripts per working folder).
    #[serde(default)]
    pub cwd: Option<PathBuf>,
}
