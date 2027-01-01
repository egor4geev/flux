use std::collections::{HashMap, HashSet};
use std::time::Duration;

use crate::api::{
    RunState, SourcePlace, TestCounts, TestEvent, TestId, TestLaunch, TestResult, TestStatus,
};
use crate::model::test_run::{Failure, OutputLog, TestCase, TestRun, TestStatuses};

/// What is kept of the output of a run and of one test.
const RUN_OUTPUT: usize = 4 * 1024 * 1024;
const TEST_OUTPUT: usize = 256 * 1024;

impl std::fmt::Debug for TestRun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TestRun")
            .field("runner", &self.runner)
            .field("counts", &self.counts())
            .finish_non_exhaustive()
    }
}

impl TestRun {
    /// The tests heard of so far.
    pub fn test_ids(&self) -> impl Iterator<Item = &TestId> {
        self.cases.iter().map(|case| &case.id)
    }
    /// Its tests can be run again one by one. Not after a file or suite failure, which has no exact
    /// test name to pass to the runner.
    pub fn can_select(&self) -> bool {
        self.can_select
    }

    pub fn can_rerun_failed(&self) -> bool {
        self.can_select && self.counts().failed > 0
    }

    /// The run `launch` is about to start.
    pub fn new(launch: &TestLaunch) -> Self {
        Self {
            runner: launch.runner,
            can_select: launch.can_select(),
            command: launch.command.clone(),
            secrets: {
                let mut values: Vec<_> = launch
                    .spec
                    .env
                    .iter()
                    .filter(|(k, v)| super::redaction::is_secret(k, v))
                    .map(|(_, v)| v.clone())
                    .collect();
                values.sort_by_key(|s| std::cmp::Reverse(s.len()));
                values
            },
            asked: launch.tests.clone(),
            state: RunState::Building,
            cases: Vec::new(),
            places: HashMap::new(),
            statuses: TestStatuses::default(),
            whole: HashSet::new(),
            // Tests of the project's own package are found under the project's name.
            titles: launch
                .root
                .file_name()
                .map(|name| (".".to_string(), name.to_string_lossy().into_owned()))
                .into_iter()
                .collect(),
            planned: 0,
            output: OutputLog::default(),
        }
    }

    pub fn apply(&mut self, event: TestEvent) {
        match event {
            TestEvent::State(state) => {
                self.state = state;
                if !self.is_active() {
                    self.leave_unfinished();
                }
            }
            TestEvent::Scope { scope, title } => {
                self.titles.insert(scope, title);
            }
            TestEvent::Whole(scope) => {
                self.whole.insert(scope);
            }
            TestEvent::Planned(tests) => self.planned = self.planned.saturating_add(tests),
            TestEvent::Started(test) => {
                if self.statuses.tests.get(&test) == Some(&TestStatus::Failed) {
                    return;
                }
                self.case(&test);
                self.statuses.set(&test, Some(TestStatus::Running));
            }
            TestEvent::Finished(result) => self.finish(result),
            TestEvent::Output(text) => self.output.push(&text, RUN_OUTPUT),
            TestEvent::TestOutput { test, text } => {
                let case = self.case(&test);
                for line in text.split_inclusive('\n') {
                    if crate::model::parsing::clean(line, false).trim().is_empty() {
                        if !case.output.is_empty() {
                            case.pending = (case.pending + 1).min(TEST_OUTPUT);
                        }
                    } else {
                        if case.pending > 0 {
                            case.output
                                .push(&"\n".repeat(std::mem::take(&mut case.pending)), TEST_OUTPUT);
                        }
                        case.output.push(line, TEST_OUTPUT);
                    }
                }
            }
        }
    }

    fn finish(&mut self, result: TestResult) {
        if result.status != TestStatus::Failed
            && self.statuses.tests.get(&result.test) == Some(&TestStatus::Failed)
        {
            return;
        }
        if result.status == TestStatus::Failed && result.test.path.is_empty() {
            self.can_select = false;
        }
        let case = self.case(&result.test);
        case.time = result.time.or(case.time);
        if result.place.is_some() {
            case.place = result.place;
        }
        self.statuses.set(&result.test, Some(result.status));
    }

    /// The test, known from now on.
    fn case(&mut self, test: &TestId) -> &mut TestCase {
        let index = *self.places.entry(test.clone()).or_insert_with(|| {
            self.cases.push(TestCase {
                id: test.clone(),
                pending: 0,
                time: None,
                place: None,
                output: OutputLog::default(),
            });
            self.cases.len() - 1
        });
        &mut self.cases[index]
    }

    /// The run is over: a test it left in the middle has no result.
    fn leave_unfinished(&mut self) {
        if self.runner == crate::TestRunner::Node
            && crate::model::launch::node_conflict(&self.failed())
        {
            self.can_select = false;
        }
        for case in &self.cases {
            if self.statuses.tests.get(&case.id) == Some(&TestStatus::Running) {
                self.statuses.set(&case.id, Some(TestStatus::Skipped));
            }
        }
    }

    pub fn state(&self) -> &RunState {
        &self.state
    }

    pub fn is_active(&self) -> bool {
        matches!(self.state, RunState::Building | RunState::Running)
    }

    pub fn counts(&self) -> TestCounts {
        self.statuses.all()
    }

    /// How many tests there will be, as far as the runner told; none — it didn't.
    pub fn planned(&self) -> Option<usize> {
        (self.planned > 0).then(|| self.planned.max(self.counts().known()))
    }

    /// How the test or the group is doing. What was asked for runs from the start, when its program
    /// may still be building; a group, until the run is over or one of its tests has failed.
    pub fn status(&self, id: &TestId) -> Option<TestStatus> {
        let known = self.statuses.get(id);
        let decided = known == Some(TestStatus::Failed)
            || known.is_some() && self.places.contains_key(id)
            || !self.is_active();
        match decided || !self.asked.iter().any(|asked| asked.contains(id)) {
            true => known,
            false => Some(TestStatus::Running),
        }
    }

    /// It came to its end: each test it was going to run has a result.
    pub(in crate::model::test_run) fn is_complete(&self) -> bool {
        let known = self.counts().known();
        let ended = matches!(self.state, RunState::Exited { code: Some(_) });
        ended && known > 0 && known >= self.planned
    }

    pub fn time(&self, test: &TestId) -> Option<Duration> {
        self.known(test)?.time
    }

    /// Where the test failed, or where it is written.
    pub fn place(&self, test: &TestId) -> Option<&SourcePlace> {
        self.known(test)?.place.as_ref()
    }

    /// What the test printed; none — nothing.
    pub fn test_output(&self, test: &TestId) -> Option<&OutputLog> {
        let output = &self.known(test)?.output;
        (!output.is_empty()).then_some(output)
    }

    /// What the run knows of a failed test, for [`failure_snapshot`](crate::failure_snapshot).
    pub fn failure(&self, test: &TestId) -> Failure {
        // Go reports a failing subtest and its parent. The useful trace is on the child.
        let speaks = |case: &&TestCase| {
            test.contains(&case.id)
                && self.status(&case.id) == Some(TestStatus::Failed)
                && !case.output.is_empty()
        };
        let detail = match self.test_output(test) {
            Some(_) => test,
            None => self.cases.iter().find(speaks).map_or(test, |case| &case.id),
        };
        Failure {
            test: test.clone(),
            detail: detail.clone(),
            title: self.group_label(test),
            command: self.command.clone(),
            secrets: self.secrets.clone(),
            place: self.place(detail).cloned(),
            output: self.test_output(detail).cloned(),
        }
    }

    /// What the whole run printed.
    pub fn output(&self) -> &OutputLog {
        &self.output
    }

    /// The failed tests in the order they were named.
    pub fn failed(&self) -> Vec<TestId> {
        self.failed_cases().map(|case| case.id.clone()).collect()
    }

    /// The failure to begin with: the first one that says something. A test with subtests stands
    /// before them and often has nothing to say itself.
    pub fn first_failed(&self) -> Option<&TestId> {
        self.failed_cases()
            .find(|case| !case.output.is_empty())
            .or_else(|| self.failed_cases().next())
            .map(|case| &case.id)
    }

    fn failed_cases(&self) -> impl Iterator<Item = &TestCase> {
        self.cases
            .iter()
            .filter(|case| self.statuses.tests.get(&case.id) == Some(&TestStatus::Failed))
    }

    fn known(&self, test: &TestId) -> Option<&TestCase> {
        self.cases.get(*self.places.get(test)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{RunConfig, TestFilter};
    use crate::model::launch::test_launch;

    fn run(asked: &[TestId]) -> TestRun {
        let mut config = RunConfig::new_project("proj-1", "Tests");
        config.command = "cargo test".into();
        let mut launch = test_launch(&config, &std::env::temp_dir())
            .unwrap()
            .unwrap();
        launch.tests = asked.to_vec();
        TestRun::new(&launch)
    }

    fn id(path: &[&str]) -> TestId {
        TestId::new("src/lib.rs", path.iter().copied())
    }

    fn finished(path: &[&str], status: TestStatus) -> TestEvent {
        TestEvent::Finished(TestResult {
            test: id(path),
            status,
            time: Some(Duration::from_millis(4)),
            place: None,
        })
    }

    #[test]
    fn a_run_goes_from_its_tests_to_their_results() {
        let mut run = run(&[]);
        assert!(run.is_active());
        for event in [
            TestEvent::State(RunState::Running),
            TestEvent::Scope {
                scope: "src/lib.rs".into(),
                title: "orbit".into(),
            },
            TestEvent::Planned(3),
            TestEvent::Started(id(&["parser", "reads"])),
        ] {
            run.apply(event);
        }
        assert_eq!(run.planned(), Some(3));
        assert_eq!(run.status(&id(&["parser"])), Some(TestStatus::Running));
        run.apply(finished(&["parser", "reads"], TestStatus::Passed));
        run.apply(finished(&["parser", "fails"], TestStatus::Failed));
        run.apply(TestEvent::TestOutput {
            test: id(&["parser", "fails"]),
            text: "left != right\n".into(),
        });
        run.apply(TestEvent::Started(id(&["slow"])));
        run.apply(TestEvent::State(RunState::Exited { code: Some(101) }));
        assert!(!run.is_active());
        assert_eq!(run.failed(), [id(&["parser", "fails"])]);
        assert_eq!(run.status(&id(&["slow"])), Some(TestStatus::Skipped));
        assert_eq!(run.counts().finished(), 3);
        let output = run.test_output(&id(&["parser", "fails"])).unwrap();
        assert_eq!(output.text(), "left != right\n");
        assert!(run.test_output(&id(&["parser", "reads"])).is_none());

        let labels = |run: &TestRun, filter, query: &str| -> Vec<String> {
            run.rows(filter, query, &Default::default())
                .into_iter()
                .map(|row| row.label)
                .collect()
        };
        assert_eq!(
            labels(&run, TestFilter::All, ""),
            ["orbit::parser", "reads", "fails", "orbit", "slow"]
        );
        assert_eq!(
            labels(&run, TestFilter::Failed, ""),
            ["orbit::parser", "fails"]
        );
        assert_eq!(labels(&run, TestFilter::All, "SLOW"), ["orbit", "slow"]);
        // The name of a group finds all of it.
        assert_eq!(
            labels(&run, TestFilter::All, "parser"),
            ["orbit::parser", "reads", "fails"]
        );
        let folded = [id(&["parser"])].into_iter().collect();
        let rows = run.rows(TestFilter::All, "", &folded);
        assert_eq!(rows.len(), 3);
        assert_eq!(
            (rows[0].group, rows[0].status),
            (Some(2), Some(TestStatus::Failed))
        );
    }

    #[test]
    fn the_failure_to_begin_with_says_something() {
        let mut run = run(&[]);
        assert_eq!(run.first_failed(), None);
        run.apply(finished(&["passes"], TestStatus::Passed));
        run.apply(finished(&["table"], TestStatus::Failed));
        run.apply(finished(&["table", "one"], TestStatus::Failed));
        assert_eq!(run.first_failed(), Some(&id(&["table"])));
        run.apply(TestEvent::TestOutput {
            test: id(&["table", "one"]),
            text: "want 1, got 2\n".into(),
        });
        assert_eq!(run.first_failed(), Some(&id(&["table", "one"])));
        assert_eq!(run.failed(), [id(&["table"]), id(&["table", "one"])]);
    }

    #[test]
    fn tests_of_the_project_itself_stand_under_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("orbit");
        std::fs::create_dir(&root).unwrap();
        let mut config = RunConfig::new_project("proj-1", "Tests");
        config.command = "go test ./...".into();
        let run = TestRun::new(&test_launch(&config, &root).unwrap().unwrap());
        let label =
            |scope: &str, path: &[&str]| run.group_label(&TestId::new(scope, path.iter().copied()));
        assert_eq!(label(".", &[]), "orbit");
        assert_eq!(label(".", &["TestTable"]), "orbit › TestTable");
        assert_eq!(label("backend", &[]), "backend");
    }

    #[test]
    fn what_was_asked_for_runs_from_the_start() {
        let mut run = run(&[id(&["parser"])]);
        assert_eq!(
            run.status(&id(&["parser", "reads"])),
            Some(TestStatus::Running)
        );
        assert_eq!(run.status(&id(&["other"])), None);
        // It didn't build: nothing ran, nothing is known.
        run.apply(TestEvent::State(RunState::Exited { code: Some(101) }));
        assert_eq!(run.status(&id(&["parser", "reads"])), None);
    }
}
