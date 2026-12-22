//! When a paused event may be retried, read from its pause reason.

use crate::event::PauseReason;

/// Extracts a scheduled retry timestamp from a [`PauseReason`], if known.
pub fn retry_hint_of(reason: &PauseReason) -> Option<u64> {
    match reason {
        PauseReason::QuotaExhausted { resets_at_unix } => *resets_at_unix,
        PauseReason::QuietHours { ends_at_unix } => Some(*ends_at_unix),
        PauseReason::CooldownActive { ends_at_unix } => Some(*ends_at_unix),
        PauseReason::RegionBlocked { .. }
        | PauseReason::RegionChecking
        | PauseReason::NoReadyAgent
        | PauseReason::OnBattery
        | PauseReason::ThermalThrottling
        | PauseReason::LowDiskSpace { .. }
        | PauseReason::ConcurrencyLimit { .. }
        | PauseReason::ContextBusy => None,
    }
}
