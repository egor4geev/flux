use flux_agent::{AgentId, Capabilities};

/// Read-only view of configured agents (mirrors `agent_registry` + `ReadyAgents` in `flux-app`).
pub trait AgentDirectory: Send + Sync {
    /// Whether the agent is enabled in Settings → Agents (`agent_settings(id).enabled`).
    fn is_enabled(&self, agent_id: &AgentId) -> bool;

    /// Whether the agent's CLI is installed and signed in (`ReadyAgents`).
    fn is_ready(&self, agent_id: &AgentId) -> bool;

    /// Capabilities advertised by the agent's factory (history/resume, rate limits, etc.).
    fn capabilities(&self, agent_id: &AgentId) -> Capabilities;

    /// Whether the agent may run private/hidden-chat automation steps (ADR-046).
    fn supports_private_sessions(&self, _agent_id: &AgentId) -> bool {
        true
    }

    /// Current default agent configured in Flux, if enabled and ready.
    fn default_agent(&self) -> Option<AgentId>;
}
