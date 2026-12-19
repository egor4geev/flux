/// The subagent a field in its view writes to (through Claude).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentTarget {
    /// The Agent call's description: «Agent · its task».
    pub description: String,
    /// The CLI's agent id (`task_started.task_id`, the result's `agentId`): what SendMessage
    /// takes; `None` before the CLI reports it.
    pub agent_id: Option<String>,
    /// A foreground agent at work: Claude waits for it, and so does the message.
    pub waits: bool,
}
