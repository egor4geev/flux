use serde::{Deserialize, Serialize};

/// Aggregated agent and subagent usage counters.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentTotals {
    pub claude: u64,
    pub gemini: u64,
    pub chatgpt: u64,
    pub other: u64,
    pub interrupt: u64,
    pub edit_accept: u64,
    pub edit_rollback: u64,
    pub subagent: u64,
}
