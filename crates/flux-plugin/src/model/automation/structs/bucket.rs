use std::time::Instant;

// --- Per-plugin token-bucket rate limiter ---

pub(in crate::model::automation) struct Bucket {
    pub(in crate::model::automation) tokens: f64,
    pub(in crate::model::automation) last: Instant,
}
