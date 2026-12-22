/// Snapshot of currently active runs (excluding the run being admitted if already counted).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ActiveCounts {
    pub total_runs: usize,
    pub code_runs: usize,
}
