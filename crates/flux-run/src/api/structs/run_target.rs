use super::super::enums::target_kind::TargetKind;
use super::run_config::RunConfig;
use super::test_id::TestId;

/// Something in a file that can be run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunTarget {
    /// The line its mark stands at, from 0: of the `fn`, the call, the script.
    pub line: usize,
    /// Its last line: the caret anywhere from `line` to it stands in the target.
    pub end: usize,
    pub kind: TargetKind,
    /// `main`, the test, the script.
    pub name: String,
    /// The test or the group of tests; none for a program or a script.
    pub test: Option<TestId>,
    /// What runs it. It is in no file: to keep it, the user saves it as a configuration.
    pub config: RunConfig,
}
