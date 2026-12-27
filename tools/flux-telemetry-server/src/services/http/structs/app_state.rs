use std::sync::Arc;

use crate::model::rate_limit::RateLimiter;
use crate::services::storage::TelemetryStore;

/// Shared axum application state.
#[derive(Clone)]
pub struct AppState {
    pub store: Arc<TelemetryStore>,
    pub rate_limiter: Arc<RateLimiter>,
    pub stats_token: Arc<str>,
}
