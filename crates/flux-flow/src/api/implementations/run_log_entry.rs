use crate::api::{AgentStepSession, RunLogEntry};
use crate::model::NodeId;

pub(in crate::api) fn is_false(value: &bool) -> bool {
    !*value
}

impl RunLogEntry {
    /// The session of the agent step `node_id`, if the run had one there.
    pub fn agent_step(&self, node_id: &NodeId) -> Option<AgentStepSession> {
        self.agent_steps
            .iter()
            .find(|s| &s.node_id == node_id)
            .cloned()
    }

    /// The run's agent steps; an entry from before per-step records gives its single session to
    /// the last agent node of its path (`is_agent`), the step it was taken from.
    pub fn agent_steps_or_legacy(
        &self,
        is_agent: impl Fn(&NodeId) -> bool,
    ) -> Vec<AgentStepSession> {
        if !self.agent_steps.is_empty() {
            return self.agent_steps.clone();
        }
        let (Some(agent_id), Some(session_id)) = (&self.agent_id, &self.session_id) else {
            return Vec::new();
        };
        let Some(node_id) = self.path.iter().rev().find(|id| is_agent(id)) else {
            return Vec::new();
        };
        vec![AgentStepSession {
            node_id: node_id.clone(),
            agent_id: agent_id.clone(),
            session_id: session_id.clone(),
            cwd: None,
        }]
    }
}
