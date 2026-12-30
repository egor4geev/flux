use super::run_target::RunTarget;

/// What can be run in a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileTargets {
    /// From top to bottom, at most one on a line.
    pub targets: Vec<RunTarget>,
    /// All the tests of the file at once; none without tests.
    pub all_tests: Option<RunTarget>,
}
