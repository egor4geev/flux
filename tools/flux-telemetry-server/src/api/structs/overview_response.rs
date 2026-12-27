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
    pub window_days: u32,
    pub as_of_day: String,
    pub summary: OverviewSummary,
    pub daily: Vec<DailyOverviewPoint>,
    pub by_version: Vec<VersionCount>,
    pub by_os: Vec<OsCount>,
    pub by_arch: Vec<ArchCount>,
    pub time_buckets_minutes: TimeBucketTotals,
}
