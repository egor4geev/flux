use serde::Serialize;

/// Minimal JSON error payload without echoing sensitive input.
#[derive(Debug, Serialize)]
pub(in crate::services::http) struct ErrorResponse {
    pub(in crate::services::http) error: String,
}
