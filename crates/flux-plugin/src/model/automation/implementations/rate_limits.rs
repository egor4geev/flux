//! The rate limit on a plugin's emitted triggers: a token bucket per plugin.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use crate::model::automation::Bucket;

/// Token bucket capacity per plugin (burst of events allowed before rate limiting).
const RATE_BUCKET_BURST: f64 = 30.0;

/// Token bucket refill rate per plugin (events per second).
const RATE_REFILL_PER_SEC: f64 = 5.0;

fn rate_buckets() -> &'static Mutex<HashMap<String, Bucket>> {
    static BUCKETS: OnceLock<Mutex<HashMap<String, Bucket>>> = OnceLock::new();
    BUCKETS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Consumes one token for `plugin`; returns `true` if allowed, `false` if rate-limited.
pub(crate) fn take_rate_token(plugin: &str) -> bool {
    let now = Instant::now();
    let mut map = rate_buckets().lock().unwrap_or_else(|p| p.into_inner());
    let bucket = map.entry(plugin.to_string()).or_insert(Bucket {
        tokens: RATE_BUCKET_BURST,
        last: now,
    });
    let elapsed = now.saturating_duration_since(bucket.last).as_secs_f64();
    bucket.tokens = (bucket.tokens + elapsed * RATE_REFILL_PER_SEC).min(RATE_BUCKET_BURST);
    bucket.last = now;
    if bucket.tokens >= 1.0 {
        bucket.tokens -= 1.0;
        true
    } else {
        false
    }
}
