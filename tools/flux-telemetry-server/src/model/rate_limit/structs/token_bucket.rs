use std::time::Instant;

/// Simple token bucket state stored exclusively in RAM.
#[derive(Debug, Clone)]
pub(in crate::model::rate_limit) struct TokenBucket {
    pub(in crate::model::rate_limit) tokens: f64,
    pub(in crate::model::rate_limit) last_refill: Instant,
}
