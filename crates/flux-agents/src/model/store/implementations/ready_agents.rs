use gpui::Global;

use crate::model::store::ReadyAgents;

impl ReadyAgents {
    pub fn contains(&self, agent_id: &str) -> bool {
        self.0.contains(agent_id)
    }
}

impl Global for ReadyAgents {}
