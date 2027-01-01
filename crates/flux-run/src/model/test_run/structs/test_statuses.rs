use std::collections::HashMap;

use crate::api::{TestCounts, TestId, TestStatus};

/// How tests are doing, by test and by group.
#[derive(Clone, Debug, Default)]
pub struct TestStatuses {
    pub(in crate::model::test_run) tests: HashMap<TestId, TestStatus>,
    /// Every group with tests in it, up to the whole scope.
    pub(in crate::model::test_run) groups: HashMap<TestId, TestCounts>,
    pub(in crate::model::test_run) all: TestCounts,
}
