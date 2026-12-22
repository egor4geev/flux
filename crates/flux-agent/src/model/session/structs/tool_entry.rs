use std::time::Instant;

use serde_json::Value;

use crate::model::session::{Entry, TaskProgress, ToolCall, ToolResult, ToolState};

#[derive(Debug, Clone, PartialEq)]
pub struct ToolEntry {
    /// Local time of ToolStart, independent of the turn clock and view lifetime.
    pub started: Instant,
    pub tool_use_id: String,
    /// Raw tool name reported by the agent (`"Edit"`, `"edit_file"`, `"mcp_flux_get_diagnostics"`).
    pub name: String,
    pub input: Value,
    pub call: ToolCall,
    pub state: ToolState,
    pub result: Option<ToolResult>,
    /// Nested subagent conversation entries (when `Capabilities::live_subagents` is true).
    pub children: Vec<Entry>,
    pub task: Option<TaskProgress>,
}
