use serde::{Deserialize, Serialize};

/// High-level active installation and engagement counters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverviewSummary {
    pub dau: u64,
    pub wau: u64,
    pub mau: u64,
    pub total_installs: u64,
    pub engaged_installs: u64,
    pub active_minutes: u64,
}
