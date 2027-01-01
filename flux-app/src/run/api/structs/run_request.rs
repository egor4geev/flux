use flux_run::{RunConfig, TestId};

use crate::run::api::StartedBy;

/// Something to run: a configuration, or what a mark in the code stands at.
#[derive(Clone, Debug)]
pub(crate) struct RunRequest {
    pub(crate) config: RunConfig,
    /// From a mark: its tab goes to the next run from a mark, a configuration keeps its own.
    pub(crate) from_mark: bool,
    /// The test or the group the mark stands at: it is running from the click on, before the
    /// runner has said a word.
    pub(crate) asked: Option<TestId>,
    /// Of its tests only these, the failed ones; empty — whatever its command runs.
    pub(crate) only: Vec<TestId>,
    pub(crate) by: StartedBy,
}
