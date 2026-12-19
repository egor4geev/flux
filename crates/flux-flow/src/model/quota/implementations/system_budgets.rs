//! System-level budgets checked before any agent: thermal state, AC power for code work, free
//! disk space and the concurrency caps.

use crate::api::PowerProvider;
use crate::event::PauseReason;
use crate::model::WorkKind;
use crate::model::quota::{ActiveCounts, ResourceBudgets};

/// Checks system-wide resource gates (thermal, battery for code, disk space, concurrency).
pub fn check_system_resources(
    power: &dyn PowerProvider,
    budgets: &ResourceBudgets,
    active: ActiveCounts,
    work_kind: WorkKind,
    requires_worktree: bool,
) -> Option<PauseReason> {
    let state = power.state();
    if state.thermal >= budgets.thermal_pause_at {
        return Some(PauseReason::ThermalThrottling);
    }
    if work_kind == WorkKind::Code && budgets.pause_code_on_battery && !state.on_power {
        return Some(PauseReason::OnBattery);
    }
    if requires_worktree
        && let Some(free) = state.free_disk_bytes
        && free < budgets.min_free_disk_bytes
    {
        return Some(PauseReason::LowDiskSpace {
            available_bytes: free,
            required_bytes: budgets.min_free_disk_bytes,
        });
    }
    if active.total_runs >= budgets.max_concurrent_runs {
        return Some(PauseReason::ConcurrencyLimit { work_kind });
    }
    if work_kind == WorkKind::Code && active.code_runs >= budgets.max_concurrent_code_runs {
        return Some(PauseReason::ConcurrencyLimit {
            work_kind: WorkKind::Code,
        });
    }
    None
}
