use crate::model::session::AgentPrompt;
use flux_agent::UserInput;

/// What waited for a read of the conversation.
pub(in crate::model::session) struct AfterRead {
    pub(in crate::model::session) start: bool,
    pub(in crate::model::session) inputs: Vec<(UserInput, Option<AgentPrompt>)>,
    pub(in crate::model::session) waiters: Vec<futures::channel::oneshot::Sender<()>>,
}
