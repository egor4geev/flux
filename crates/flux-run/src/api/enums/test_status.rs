/// How a test is doing, or how it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TestStatus {
    Running,
    Passed,
    Failed,
    Skipped,
}
