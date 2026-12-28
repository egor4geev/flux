use serde::Deserialize;

/// Query parameters for weekly cohort retention (`/retention`).
#[derive(Debug, Deserialize)]
pub(in crate::services::http) struct WeeksQuery {
    pub(in crate::services::http) weeks: Option<u32>,
}
