use crate::api::{SourcePlace, TestId};
use crate::model::test_run::OutputLog;

/// A failed test with what its run knows of it: [`failure_snapshot`](crate::failure_snapshot) makes
/// the agent's context from it. As small as the test itself, however long the run is.
pub struct Failure {
    pub(in crate::model::test_run) test: TestId,
    /// The test that says what is wrong: `test` or one of its subtests.
    pub(in crate::model::test_run) detail: TestId,
    pub(in crate::model::test_run) title: String,
    pub(in crate::model::test_run) command: String,
    pub(in crate::model::test_run) secrets: Vec<String>,
    pub(in crate::model::test_run) place: Option<SourcePlace>,
    pub(in crate::model::test_run) output: Option<OutputLog>,
}
