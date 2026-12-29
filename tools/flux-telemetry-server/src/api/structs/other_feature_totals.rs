use serde::{Deserialize, Serialize};

/// Aggregated counters for updates and official plugins.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OtherFeatureTotals {
    pub update_applied: u64,
    pub plugin_official: u64,
}
