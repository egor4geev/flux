use crate::api::ThermalLevel;
use crate::model::quota::ResourceBudgets;

/// Default optimization and safety budgets (Roadmap → "Оптимизация — с первой части").
pub const DEFAULT_MAX_CONCURRENT_RUNS: usize = 2;

pub const DEFAULT_MAX_CONCURRENT_CODE_RUNS: usize = 1;

pub const DEFAULT_SESSION_IDLE_TIMEOUT_SECS: u64 = 10 * 60;

pub const DEFAULT_MIN_FREE_DISK_BYTES: u64 = 20 * 1024 * 1024 * 1024; // 20 GiB

impl Default for ResourceBudgets {
    fn default() -> Self {
        Self {
            max_concurrent_runs: DEFAULT_MAX_CONCURRENT_RUNS,
            max_concurrent_code_runs: DEFAULT_MAX_CONCURRENT_CODE_RUNS,
            session_idle_timeout_secs: DEFAULT_SESSION_IDLE_TIMEOUT_SECS,
            min_free_disk_bytes: DEFAULT_MIN_FREE_DISK_BYTES,
            pause_code_on_battery: true,
            thermal_pause_at: ThermalLevel::Serious,
        }
    }
}
