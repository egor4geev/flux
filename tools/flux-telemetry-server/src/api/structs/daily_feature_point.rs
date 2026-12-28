use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Daily feature and anonymous error counts for time-series charts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyFeaturePoint {
    pub day: String,
    pub features: BTreeMap<String, u64>,
    pub errors: BTreeMap<String, u64>,
}
