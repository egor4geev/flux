use std::time::Duration;

use super::super::enums::test_status::TestStatus;
use super::source_place::SourcePlace;
use super::test_id::TestId;

/// How a test ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestResult {
    pub test: TestId,
    pub status: TestStatus,
    /// As the runner says, or as measured by its output.
    pub time: Option<Duration>,
    /// Where it failed; of the others, where they are written, when the runner says.
    pub place: Option<SourcePlace>,
}
