/// `system/task_*`: a subagent (`local_agent`) or a background command (`local_bash`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TaskEvent {
    /// "task_started", "task_progress", "task_updated", "task_notification".
    pub kind: String,
    pub task_id: String,
    /// The Agent or Bash call it belongs to.
    pub tool_use_id: Option<String>,
    pub description: Option<String>,
    pub task_type: Option<String>,
    /// running, completed, failed, killed, stopped…
    pub status: Option<String>,
    pub summary: Option<String>,
    pub last_tool: Option<String>,
    pub tokens: Option<u64>,
    pub tool_uses: Option<u64>,
    pub background: bool,
}
