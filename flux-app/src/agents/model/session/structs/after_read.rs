use flux_agent::UserInput;

/// What waited for a read of the conversation.
pub(in crate::agents::model::session) struct AfterRead {
    pub(in crate::agents::model::session) start: bool,
    pub(in crate::agents::model::session) inputs: Vec<(UserInput, Option<String>)>,
    pub(in crate::agents::model::session) waiters: Vec<futures::channel::oneshot::Sender<()>>,
}
