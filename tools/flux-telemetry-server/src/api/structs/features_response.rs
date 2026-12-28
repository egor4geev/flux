use serde::{Deserialize, Serialize};

use super::daily_feature_point::DailyFeaturePoint;
use super::feature_totals::FeatureTotals;

/// Response payload returned by `GET /v1/stats/features`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeaturesResponse {
    pub window_days: u32,
    pub as_of_day: String,
    pub totals: FeatureTotals,
    pub daily: Vec<DailyFeaturePoint>,
}
