use crate::model::session::AgentPrompt;
use flux_agent::UserInput;

/// A message written while the turn before it is being stopped. The chat shows it as queued; the
/// agent gets it once that turn is over.
pub(in crate::model::session) struct HeldSend {
    /// Names the queued entry of the chat.
    pub(in crate::model::session) uuid: String,
    pub(in crate::model::session) input: UserInput,
    pub(in crate::model::session) prompt: Option<AgentPrompt>,
}
