use std::time::Duration;

use super::super::enums::test_status::TestStatus;
use super::test_id::TestId;

/// A line of the list of tests: a group, or a test under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestRow {
    pub id: TestId,
    /// `flux_run::parser`, `reads_a_pair`.
    pub label: String,
    /// The tests of the group that are listed; none for a test.
    pub group: Option<usize>,
    pub status: Option<TestStatus>,
    pub time: Option<Duration>,
}
