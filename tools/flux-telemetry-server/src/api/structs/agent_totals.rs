use serde::{Deserialize, Serialize};

/// Aggregated agent and subagent usage counters.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentTotals {
    pub agent_claude: u64,
    pub agent_gemini: u64,
    pub agent_chatgpt: u64,
    pub agent_other: u64,
    pub subagent: u64,
}
