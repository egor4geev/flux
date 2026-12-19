use flux_agent::UserInput;

use crate::agents::model::session::HistoryState;

/// The conversation's place and what waits for it to be read.
pub(in crate::agents::model::session) struct History {
    pub(in crate::agents::model::session) state: HistoryState,
    /// Times the transcript was read: the remote hub takes what came with a new read as known.
    pub(in crate::agents::model::session) loads: u32,
    /// The backend starts once the conversation is read (its new turn goes after the old ones).
    pub(in crate::agents::model::session) start: bool,
    /// Messages sent meanwhile, with the text the agent reads instead (when given).
    pub(in crate::agents::model::session) inputs: Vec<(UserInput, Option<String>)>,
    pub(in crate::agents::model::session) waiters: Vec<futures::channel::oneshot::Sender<()>>,
}
