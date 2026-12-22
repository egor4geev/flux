use serde::{Deserialize, Serialize};

use crate::api::Condition;
use crate::model::QuietHours;

/// Guard node: allow/deny list, cooldown, streak limit, quiet hours, and payload condition.
/// Emits `"pass"` when allowed, `"skip"` when filtered out (or pauses during quiet hours).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuardConfig {
    /// If non-empty, `origin_target` (or context key) must match one of these entries.
    #[serde(default)]
    pub allow_targets: Vec<String>,
    /// Targets explicitly blocked from triggering this branch.
    #[serde(default)]
    pub deny_targets: Vec<String>,
    /// Minimum seconds between automated runs for the same context key.
    #[serde(default)]
    pub cooldown_secs: u64,
    /// Maximum consecutive automated runs for the same context key without user reset (`0` = unlimited).
    #[serde(default)]
    pub max_streak: u32,
    /// Optional local-time quiet hours window (e.g. 23:00–09:00).
    #[serde(default)]
    pub quiet_hours: Option<QuietHours>,
    /// Optional structured condition on the current run variables/payload.
    #[serde(default)]
    pub condition: Option<Condition>,
}
