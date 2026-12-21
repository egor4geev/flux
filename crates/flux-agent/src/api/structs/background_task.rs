/// A background command or subagent tracked by the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundTask {
    pub task_id: String,
    /// `"local_bash"`, `"local_agent"`, …
    pub task_type: String,
    pub description: String,
}
