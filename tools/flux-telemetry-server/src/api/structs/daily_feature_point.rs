use serde::{Deserialize, Serialize};

/// Daily feature and anonymous error counts for time-series charts.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyFeaturePoint {
    pub day: String,
    pub agent_turns: u64,
    pub boards: u64,
    pub flows: u64,
    pub run_test_dap: u64,
    pub errors: u64,
}
