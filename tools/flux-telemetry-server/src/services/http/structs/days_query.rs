use serde::Deserialize;

/// Query parameters for rolling-day stats endpoints (`/overview`, `/features`).
#[derive(Debug, Deserialize)]
pub(in crate::services::http) struct DaysQuery {
    pub(in crate::services::http) days: Option<u32>,
}
