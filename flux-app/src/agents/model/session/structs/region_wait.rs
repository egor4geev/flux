use flux_agent::UserInput;

/// What waits for an answer of the country check: the process's start and the messages, which go
/// in their order once it allows.
#[derive(Default)]
pub(in crate::agents::model::session) struct RegionWait {
    pub(in crate::agents::model::session) waiting: bool,
    pub(in crate::agents::model::session) start: bool,
    pub(in crate::agents::model::session) inputs: Vec<UserInput>,
}
