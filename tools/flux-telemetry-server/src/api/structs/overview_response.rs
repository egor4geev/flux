use serde::{Deserialize, Serialize};

use super::arch_count::ArchCount;
use super::daily_overview_point::DailyOverviewPoint;
use super::os_count::OsCount;
use super::overview_summary::OverviewSummary;
use super::time_bucket_totals::TimeBucketTotals;
use super::version_count::VersionCount;

/// Response payload returned by `GET /v1/stats/overview`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverviewResponse {
    pub days: u32,
    pub channel: String,
    pub exclude_internal: bool,
    pub summary: OverviewSummary,
    pub daily: Vec<DailyOverviewPoint>,
    pub versions: Vec<VersionCount>,
    pub operating_systems: Vec<OsCount>,
    pub architectures: Vec<ArchCount>,
    pub session_durations: Vec<serde_json::Value>,
    pub time_buckets: TimeBucketTotals,
}
