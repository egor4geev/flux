use crate::api::{LiveRunId, LiveRunState};

/// What an agent runs or debugs in the window now: the strip on its card in the console.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveRun {
    pub id: LiveRunId,
    /// The configuration, or the test.
    pub title: String,
    pub state: LiveRunState,
}
