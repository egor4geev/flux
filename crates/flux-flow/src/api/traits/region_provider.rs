use flux_agent::AgentId;

use crate::api::RegionVerdict;

/// Per-agent region policy provider (`RegionGuard` in `flux-app`).
pub trait RegionProvider: Send + Sync {
    fn verdict_for(&self, agent_id: &AgentId) -> RegionVerdict;
}
