/// How many tests of a run or of a group are where.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TestCounts {
    pub running: usize,
    pub passed: usize,
    pub failed: usize,
    pub skipped: usize,
}
