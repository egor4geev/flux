use serde::{Deserialize, Serialize};

use crate::api::WorkKind;

/// Why a run or event was paused instead of running immediately.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PauseReason {
    /// Every candidate agent is at or above its quota reserve (or rejected).
    QuotaExhausted { resets_at_unix: Option<u64> },
    /// Every candidate agent is blocked by the region check (e.g. `RU` or unknown IP).
    RegionBlocked { country: Option<String> },
    /// Country check is still in progress.
    RegionChecking,
    /// No enabled and ready agent is available in the router's candidate list.
    NoReadyAgent,
    /// Laptop is on battery power and the branch performs code work.
    OnBattery,
    /// System thermal state is serious or critical.
    ThermalThrottling,
    /// Free disk space is below the configured minimum for creating a worktree.
    LowDiskSpace {
        available_bytes: u64,
        required_bytes: u64,
    },
    /// Active run cap reached (max 2 flow runs or max 1 code run).
    ConcurrencyLimit { work_kind: WorkKind },
    /// Another run is already active for the same `(flow_id, context_key)` (chat or task).
    ContextBusy,
    /// Per-target cooldown is active while draining a queued event.
    CooldownActive { ends_at_unix: u64 },
    /// Currently inside the node's configured quiet hours.
    QuietHours { ends_at_unix: u64 },
}
