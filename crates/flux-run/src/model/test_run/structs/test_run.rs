use std::collections::{HashMap, HashSet};

use crate::api::{RunState, TestId, TestRunner};
use crate::model::test_run::{OutputLog, TestCase, TestStatuses};

/// A run of tests, as far as its events told ([`TestRun::apply`]).
#[derive(Clone)]
pub struct TestRun {
    pub(in crate::model::test_run) can_select: bool,
    pub(in crate::model::test_run) command: String,
    pub(in crate::model::test_run) secrets: Vec<String>,
    pub(in crate::model::test_run) runner: TestRunner,
    /// What was asked for; empty — everything the command runs.
    pub(in crate::model::test_run) asked: Vec<TestId>,
    pub(in crate::model::test_run) state: RunState,
    /// The tests in the order the runner named them, and where each is in it.
    pub(in crate::model::test_run) cases: Vec<TestCase>,
    pub(in crate::model::test_run) places: HashMap<TestId, usize>,
    pub(in crate::model::test_run) statuses: TestStatuses,
    /// The scopes that ran whole ([`TestEvent::Whole`](crate::TestEvent::Whole)).
    pub(in crate::model::test_run) whole: HashSet<String>,
    /// What people call the scopes.
    pub(in crate::model::test_run) titles: HashMap<String, String>,
    pub(in crate::model::test_run) planned: usize,
    pub(in crate::model::test_run) output: OutputLog,
}
