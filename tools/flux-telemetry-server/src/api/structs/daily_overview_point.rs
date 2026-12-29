use serde::{Deserialize, Serialize};

/// Single day data point in the overview time series.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyOverviewPoint {
    pub day: String,
    pub new_installs: u64,
    pub active_installs: u64,
    pub active_minutes: u64,
}
