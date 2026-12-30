use std::time::Duration;

use crate::api::{SourcePlace, TestId};
use crate::model::test_run::OutputLog;

/// A test of a run. How it is doing is in the run's [`TestStatuses`](super::super::TestStatuses).
#[derive(Clone, Debug)]
pub(in crate::model::test_run) struct TestCase {
    pub(in crate::model::test_run) id: TestId,
    pub(in crate::model::test_run) time: Option<Duration>,
    pub(in crate::model::test_run) place: Option<SourcePlace>,
    pub(in crate::model::test_run) pending: usize,
    pub(in crate::model::test_run) output: OutputLog,
}
