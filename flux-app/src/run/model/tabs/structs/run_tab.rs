use std::time::{Duration, Instant};

use flux_run::{RunState, TestId, TestRun};
use flux_term::Transcript;
use gpui::Task;

use crate::run::api::{RunRequest, StoppedBy};

/// A run: the last one of what the tab runs, whether it goes on or has ended.
#[derive(Debug)]
pub(crate) struct RunTab {
    pub(crate) id: u64,
    pub(crate) request: RunRequest,
    pub(crate) state: RunState,
    pub(crate) started_at: Option<Instant>,
    /// How long it took; none while it goes on.
    pub(crate) took: Option<Duration>,
    /// Its tests; none — it is a program.
    pub(crate) tests: Option<TestRun>,
    /// The test whose output is shown; none — the output of the whole run.
    pub(crate) shown: Option<TestId>,
    /// When it was asked to stop: the way it ends then is no failure.
    pub(crate) stopped_at: Option<Instant>,
    /// What starts here once it has ended.
    pub(crate) again: Option<RunRequest>,
    /// Who asked it to stop, once somebody has.
    pub(crate) stopped_by: StoppedBy,
    /// Stops the tests of an agent when their time is over.
    pub(in crate::run) timeout: Option<Task<()>>,
    /// Of all the runs of the window: a tab has another one after each start, so an agent that asks
    /// for its run never gets the next one.
    pub(crate) serial: u64,
    /// What the program prints, as plain text: for the agents. The tests keep their own.
    pub(crate) output: Transcript,
    /// Telemetry has this run.
    pub(crate) counted: bool,
}
