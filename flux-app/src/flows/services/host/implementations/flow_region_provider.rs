use flux_agent::AgentId;
use flux_flow::{RegionProvider, RegionVerdict};

use crate::flows::services::host::FlowRegionProvider;

impl RegionProvider for FlowRegionProvider {
    fn verdict_for(&self, agent_id: &AgentId) -> RegionVerdict {
        self.mirrors
            .inner
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .regions
            .get(agent_id.as_str())
            .cloned()
            .unwrap_or(RegionVerdict::Checking)
    }
}
