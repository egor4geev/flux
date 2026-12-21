use std::time::{Instant, SystemTime};

use flux_agent::RateLimits;

/// Cached subscription rate limits for an agent, with monotonic and wall-clock fetch timestamps.
#[derive(Clone, Debug)]
pub(in crate::model::store) struct CachedLimits {
    pub(in crate::model::store) fetched_at: Instant,
    pub(in crate::model::store) fetched_wall: SystemTime,
    pub(in crate::model::store) limits: RateLimits,
}
