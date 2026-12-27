use std::collections::HashMap;
use std::sync::Mutex;

use super::token_bucket::TokenBucket;

/// Ephemeral in-memory rate limiter for event ingestion.
///
/// Tracks only a global bucket and per-`install_id` buckets in memory; never reads or persists
/// client IP addresses.
pub struct RateLimiter {
    pub(in crate::model::rate_limit) global: Mutex<TokenBucket>,
    pub(in crate::model::rate_limit) per_install: Mutex<HashMap<String, TokenBucket>>,
    pub(in crate::model::rate_limit) global_rps: f64,
    pub(in crate::model::rate_limit) global_burst: f64,
    pub(in crate::model::rate_limit) install_rps: f64,
    pub(in crate::model::rate_limit) install_burst: f64,
}
