use flux_agent::AgentId;

use crate::model::graph::AgentCandidate;

pub(in crate::model::graph) fn default_reserve_5h_pct() -> u8 {
    20
}

impl AgentCandidate {
    pub fn id(&self) -> AgentId {
        AgentId::new(self.agent_id.clone())
    }
}
