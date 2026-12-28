use serde::{Deserialize, Serialize};

/// Aggregated chat board usage counters.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardTotals {
    pub board_show: u64,
    pub board_save: u64,
}
