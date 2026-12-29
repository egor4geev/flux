use serde::{Deserialize, Serialize};

/// Aggregated chat board usage counters.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardTotals {
    pub live_preview: u64,
    pub inspector_send: u64,
    pub network_allow: u64,
    pub show: u64,
    pub save: u64,
}
