use serde::{Deserialize, Serialize};

/// Total active minutes across all 7 workspace time buckets.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeBucketTotals {
    pub time_editor: u64,
    pub time_chat: u64,
    pub time_git: u64,
    pub time_board: u64,
    pub time_flow: u64,
    pub time_terminal: u64,
    pub time_other: u64,
}
