use flux_agent::AgentId;

use crate::api::AgentDirectory;
use crate::model::engine::PrivateAgentDirectory;

impl AgentDirectory for PrivateAgentDirectory<'_> {
    fn is_enabled(&self, agent_id: &AgentId) -> bool {
        self.0.is_enabled(agent_id) && self.0.supports_private_sessions(agent_id)
    }

    fn is_ready(&self, agent_id: &AgentId) -> bool {
        self.0.is_ready(agent_id) && self.0.supports_private_sessions(agent_id)
    }

    fn capabilities(&self, agent_id: &AgentId) -> flux_agent::Capabilities {
        self.0.capabilities(agent_id)
    }

    fn supports_private_sessions(&self, agent_id: &AgentId) -> bool {
        self.0.supports_private_sessions(agent_id)
    }

    fn default_agent(&self) -> Option<AgentId> {
        self.0
            .default_agent()
            .filter(|id| self.0.supports_private_sessions(id))
    }
}
