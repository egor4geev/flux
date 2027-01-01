use super::super::structs::test_id::TestId;
use super::super::structs::test_result::TestResult;
use super::run_state::RunState;

/// What happens in a run of tests, in the order it happens.
#[derive(Clone, Debug, PartialEq)]
pub enum TestEvent {
    /// The run goes from `Building` (its `pre_launch`) to `Running` to `Exited` or `Failed`: nothing
    /// follows the last two.
    State(RunState),
    /// What people call a scope ([`TestId::scope`]): `flux_run` for `crates/flux-run/src/lib.rs`. A
    /// scope without it is shown as it is.
    Scope {
        scope: String,
        title: String,
    },
    /// Every test of the scope has run, none was left out by a filter: one that was known there and
    /// hasn't come up is gone (renamed, deleted).
    Whole(String),
    /// This many more tests are going to run.
    Planned(usize),
    Started(TestId),
    Finished(TestResult),
    /// What the run prints, ready for a terminal: colors, and traces as links.
    Output(String),
    /// What one test printed and why it failed, as [`Output`](Self::Output).
    TestOutput {
        test: TestId,
        text: String,
    },
}
