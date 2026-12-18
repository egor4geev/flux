use serde::{Deserialize, Serialize};

use crate::api::ThermalLevel;

/// Runtime resource budgets for the flow engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceBudgets {
    /// Maximum simultaneous automation runs (default 2).
    pub max_concurrent_runs: usize,
    /// Maximum simultaneous code-editing automation runs (default 1).
    pub max_concurrent_code_runs: usize,
    /// Close idle reusable agent processes after this many seconds without events (default 600 s).
    pub session_idle_timeout_secs: u64,
    /// Minimum free disk bytes required before creating a git worktree (default 20 GiB).
    pub min_free_disk_bytes: u64,
    /// Pause new code tasks when running on battery power (chat tasks keep running).
    pub pause_code_on_battery: bool,
    /// Pause all new sessions when system thermal state is at or above this threshold.
    pub thermal_pause_at: ThermalLevel,
}
