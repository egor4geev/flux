use crate::model::session::AgentPrompt;
use flux_agent::UserInput;

/// What waits for an answer of the country check: the process's start and the messages, which go
/// in their order once it allows.
#[derive(Default)]
pub(in crate::model::session) struct RegionWait {
    pub(in crate::model::session) waiting: bool,
    pub(in crate::model::session) start: bool,
    pub(in crate::model::session) inputs: Vec<(UserInput, Option<AgentPrompt>)>,
}
