use serde::{Deserialize, Serialize};

use super::cohort_retention::CohortRetention;

/// Response payload returned by `GET /v1/stats/retention`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RetentionResponse {
    pub weeks: u32,
    pub channel: String,
    pub exclude_internal: bool,
    pub cohorts: Vec<CohortRetention>,
}
