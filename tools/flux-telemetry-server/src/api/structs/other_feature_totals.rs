use serde::{Deserialize, Serialize};

/// Aggregated counters for region guard and official plugins.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OtherFeatureTotals {
    pub region_block: u64,
    pub plugin_official: u64,
}
