use crate::model::session::AgentPrompt;
use flux_agent::UserInput;

use crate::model::session::HistoryState;

/// The conversation's place and what waits for it to be read.
pub(in crate::model::session) struct History {
    pub(in crate::model::session) state: HistoryState,
    /// Times the transcript was read: the remote hub takes what came with a new read as known.
    pub(in crate::model::session) report: Option<crate::model::progress::ProgressOverride>,
    pub(in crate::model::session) loads: u32,
    /// The backend starts once the conversation is read (its new turn goes after the old ones).
    pub(in crate::model::session) start: bool,
    /// Messages sent meanwhile, with the text the agent reads instead (when given).
    pub(in crate::model::session) inputs: Vec<(UserInput, Option<AgentPrompt>)>,
    pub(in crate::model::session) waiters: Vec<futures::channel::oneshot::Sender<()>>,
}
