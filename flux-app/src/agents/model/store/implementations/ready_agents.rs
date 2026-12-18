use gpui::Global;

use crate::agents::model::store::ReadyAgents;

impl ReadyAgents {
    pub(crate) fn contains(&self, agent_id: &str) -> bool {
        self.0.contains(agent_id)
    }
}

impl Global for ReadyAgents {}
