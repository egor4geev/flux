use std::time::{Duration, Instant};

use flux_run::{RunKind, RunState, TestId, TestStatus};
use flux_term::Transcript;

use crate::run::api::{RunRequest, StartedBy, StoppedBy};
use crate::run::model::tabs::RunTab;

/// How much of what a program prints is kept for the agents, in bytes: those that started it read it
/// whole.
const KEPT_OF_AN_AGENT: usize = 1024 * 1024;
/// The terminal keeps the output of the user's own runs already.
const KEPT_OF_A_PERSON: usize = 256 * 1024;

impl RunTab {
    pub(in crate::run::model) fn new(id: u64, request: RunRequest) -> Self {
        let kept = match request.by {
            StartedBy::Person => KEPT_OF_A_PERSON,
            StartedBy::Agent(_) => KEPT_OF_AN_AGENT,
        };
        Self {
            id,
            request,
            state: RunState::Running,
            started_at: Some(Instant::now()),
            took: None,
            tests: None,
            shown: None,
            stopped_at: None,
            again: None,
            stopped_by: StoppedBy::default(),
            timeout: None,
            serial: id,
            output: Transcript::new(kept),
            counted: false,
        }
    }

    pub(crate) fn is_active(&self) -> bool {
        matches!(self.state, RunState::Building | RunState::Running)
    }

    /// Tests, whether Flux reads their results or only shows what they print.
    pub(crate) fn is_test(&self) -> bool {
        self.tests.is_some() || self.request.config.kind == RunKind::Test
    }

    /// It failed: neither ended well nor was stopped.
    pub(crate) fn is_failed(&self) -> bool {
        match &self.state {
            RunState::Failed { .. } => true,
            RunState::Exited { code } => *code != Some(0) && self.stopped_at.is_none(),
            RunState::Idle | RunState::Building | RunState::Running => false,
        }
    }

    /// The user stopped it.
    pub(crate) fn is_stopped(&self) -> bool {
        self.stopped_at.is_some() && !self.is_active()
    }

    /// None of its tests ran: they were all skipped.
    pub(crate) fn is_skipped(&self) -> bool {
        let of_tests = self.tests.as_ref().and_then(|run| run.counts().status());
        !self.is_active() && !self.is_failed() && of_tests == Some(TestStatus::Skipped)
    }

    /// How long it has been going, or took.
    pub(crate) fn time(&self) -> Duration {
        self.took
            .or_else(|| self.started_at.map(|at| at.elapsed()))
            .unwrap_or_default()
    }

    /// The run is over. Of tests a failed one comes to the screen, unless the user looks at another.
    pub(in crate::run) fn end(&mut self, state: RunState) {
        self.timeout = None;
        self.took = self.started_at.map(|at| at.elapsed());
        self.state = state;
        if let Some(tests) = &self.tests
            && self.shown.is_none()
        {
            self.shown = tests.first_failed().cloned();
        }
    }

    /// The test is running here.
    pub(in crate::run::model::tabs) fn is_running(&self, test: &TestId) -> bool {
        if !self.is_active() {
            return false;
        }
        match &self.tests {
            Some(tests) if tests.is_active() => tests.status(test) == Some(TestStatus::Running),
            // Only just started: what was asked for.
            _ => self.request.asks_for(test),
        }
    }
}
