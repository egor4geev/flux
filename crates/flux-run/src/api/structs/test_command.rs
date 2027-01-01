use super::super::enums::test_runner::TestRunner;
use super::run_spec::RunSpec;

/// A run of tests the way its people start it: nothing is added for reading the results.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestCommand {
    pub runner: TestRunner,
    pub spec: RunSpec,
    /// Where in the arguments more keys of the runner go.
    pub keys: usize,
}
