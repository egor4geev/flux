use std::time::{Duration, Instant};

use flux_run::{RunState, TestId, TestRun};

use crate::run::api::RunRequest;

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
    /// Telemetry has this run.
    pub(crate) counted: bool,
}
