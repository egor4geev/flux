use flux_agent::Capabilities;

#[derive(Clone, Debug)]
pub(crate) struct AgentMirror {
    pub enabled: bool,
    pub ready: bool,
    pub capabilities: Capabilities,
    pub supports_private_sessions: bool,
}
