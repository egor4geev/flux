use crate::agents::model::composer::AgentTarget;
use crate::i18n::trf;

impl AgentTarget {
    /// What Claude gets: the message and whom to pass it on to.
    pub fn message(&self, body: &str) -> String {
        let head = match &self.agent_id {
            Some(id) => trf(
                "A message for the subagent «{0}» (agent id {1}), written in its view — pass it on to the agent with SendMessage:",
                &[&self.description, id],
            ),
            None => trf(
                "A message for the subagent «{0}», written in its view — pass it on to the agent with SendMessage:",
                &[&self.description],
            ),
        };
        format!("{head}\n\n{body}")
    }
}
