use std::path::PathBuf;

use flux_run::{RunConfig, TestId};

/// What the user asked to debug: what a run would start.
#[derive(Clone, Debug)]
pub struct DebugRequest {
    /// The project.
    pub root: PathBuf,
    pub config: RunConfig,
    /// Of its tests only these: the one a mark in the code stands at. Empty — whatever its command
    /// runs.
    pub tests: Vec<TestId>,
}
