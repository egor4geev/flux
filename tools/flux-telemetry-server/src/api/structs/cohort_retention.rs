use serde::{Deserialize, Serialize};

/// Weekly installation cohort with D1, D7, and D30 retention counts and rates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CohortRetention {
    pub cohort_week: String,
    pub cohort_start_day: String,
    pub installs: u64,
    pub d1_retained: u64,
    pub d1_rate: Option<f64>,
    pub d7_retained: u64,
    pub d7_rate: Option<f64>,
    pub d30_retained: u64,
    pub d30_rate: Option<f64>,
}
