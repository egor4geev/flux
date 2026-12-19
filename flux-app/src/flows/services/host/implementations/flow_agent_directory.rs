use flux_agent::{AgentId, Capabilities};
use flux_flow::AgentDirectory;

use crate::flows::services::host::FlowAgentDirectory;

impl AgentDirectory for FlowAgentDirectory {
    fn is_enabled(&self, agent_id: &AgentId) -> bool {
        self.mirrors
            .inner
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .agents
            .get(agent_id.as_str())
            .is_some_and(|a| a.enabled)
    }

    fn is_ready(&self, agent_id: &AgentId) -> bool {
        self.mirrors
            .inner
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .agents
            .get(agent_id.as_str())
            .is_some_and(|a| a.ready)
    }

    fn capabilities(&self, agent_id: &AgentId) -> Capabilities {
        self.mirrors
            .inner
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .agents
            .get(agent_id.as_str())
            .map(|a| a.capabilities)
            .unwrap_or_default()
    }

    fn supports_private_sessions(&self, agent_id: &AgentId) -> bool {
        self.mirrors
            .inner
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .agents
            .get(agent_id.as_str())
            .is_none_or(|a| a.supports_private_sessions)
    }

    fn default_agent(&self) -> Option<AgentId> {
        self.mirrors
            .inner
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .default_agent
            .clone()
    }
}
