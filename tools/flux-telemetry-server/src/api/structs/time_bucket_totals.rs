use serde::{Deserialize, Serialize};

/// Total active minutes across all 8 workspace time buckets.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeBucketTotals {
    pub editor: u64,
    pub chat: u64,
    pub git: u64,
    pub board: u64,
    pub flow: u64,
    pub terminal: u64,
    pub debug_run: u64,
    pub other: u64,
}
