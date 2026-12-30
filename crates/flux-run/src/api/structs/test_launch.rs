use std::path::PathBuf;

use super::super::enums::test_runner::TestRunner;
use super::run_spec::RunSpec;
use super::test_id::TestId;

/// How to start tests so that their results can be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestLaunch {
    pub runner: TestRunner,
    /// What a script of the project (`npm test`) gives the runner; empty for the runner itself.
    pub(crate) script: Vec<String>,
    /// Scripts can contain arguments the caller cannot remove for a retry.
    pub(crate) script_selectable: bool,
    /// The project: the scopes of its tests ([`TestId::scope`]) are relative to it.
    pub root: PathBuf,
    /// The command with what makes the runner tell more than it tells people.
    pub spec: RunSpec,
    /// The command as the user wrote it.
    pub command: String,
    /// The file the runner writes its report to, when the output isn't enough.
    pub report: Option<PathBuf>,
    /// What is asked for; empty — all the tests the command runs.
    pub tests: Vec<TestId>,
}
