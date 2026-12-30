use super::super::enums::test_status::TestStatus;
use super::super::structs::test_counts::TestCounts;

impl TestCounts {
    /// Tests that have ended, one way or another.
    pub fn finished(&self) -> usize {
        self.passed + self.failed + self.skipped
    }

    /// All the tests it knows of.
    pub fn known(&self) -> usize {
        self.finished() + self.running
    }

    /// What the tests together come to: one failed test fails the group.
    pub fn status(&self) -> Option<TestStatus> {
        [
            (self.failed, TestStatus::Failed),
            (self.running, TestStatus::Running),
            (self.passed, TestStatus::Passed),
            (self.skipped, TestStatus::Skipped),
        ]
        .into_iter()
        .find_map(|(count, status)| (count > 0).then_some(status))
    }

    pub(crate) fn of(&mut self, status: TestStatus) -> &mut usize {
        match status {
            TestStatus::Running => &mut self.running,
            TestStatus::Passed => &mut self.passed,
            TestStatus::Failed => &mut self.failed,
            TestStatus::Skipped => &mut self.skipped,
        }
    }
}
