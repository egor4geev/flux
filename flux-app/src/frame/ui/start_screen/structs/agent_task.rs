use std::path::PathBuf;

/// A task to start an agent's chat with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AgentTask {
    pub(crate) text: String,
    /// `None` — a chat without a project.
    pub(crate) project: Option<PathBuf>,
    /// The agent's id.
    pub(crate) agent: String,
    /// The agent's mode, by its id; `None` — as the settings say.
    pub(crate) mode: Option<String>,
}
