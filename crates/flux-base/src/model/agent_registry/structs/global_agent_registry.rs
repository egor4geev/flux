use flux_agent::AgentRegistry;

pub(in crate::model::agent_registry) struct GlobalAgentRegistry(
    pub(in crate::model::agent_registry) AgentRegistry,
);
