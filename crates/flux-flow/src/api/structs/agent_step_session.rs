use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::model::NodeId;

/// The session one agent step of a run worked in (a [`RunLogEntry`]'s `agent_steps`).
///
/// [`RunLogEntry`]: crate::RunLogEntry
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStepSession {
    pub node_id: NodeId,
    pub agent_id: String,
    pub session_id: String,
    /// The folder the agent worked in: agents keep their transcripts per working folder, so the
    /// step's history is found by it after its session left memory.
    #[serde(default)]
    pub cwd: Option<PathBuf>,
}
