use serde::{Deserialize, Serialize};

use super::cohort_retention::CohortRetention;

/// Response payload returned by `GET /v1/stats/retention`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RetentionResponse {
    pub weeks: u32,
    pub as_of_day: String,
    pub cohorts: Vec<CohortRetention>,
}
