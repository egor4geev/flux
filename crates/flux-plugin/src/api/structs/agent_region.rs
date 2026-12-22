//! One agent's country check state (API 0.7).

use crate::api::RegionState;

/// One agent's country check state (API 0.7).
#[derive(Debug, Clone, PartialEq)]
pub struct AgentRegion {
    pub agent: String,
    pub agent_name: String,
    pub state: RegionState,
}
