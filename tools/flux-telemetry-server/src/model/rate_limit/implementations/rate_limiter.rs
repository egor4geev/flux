use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::super::structs::rate_limiter::RateLimiter;
use super::super::structs::token_bucket::TokenBucket;

const MAX_TRACKED_INSTALLS: usize = 8192;
const STALE_BUCKET_TTL: Duration = Duration::from_secs(300);

impl RateLimiter {
    /// Creates a new in-memory rate limiter.
    pub fn new(global_rps: u32, global_burst: u32, install_rpm: u32) -> Self {
        let now = Instant::now();
        let global_burst_f = f64::from(global_burst.max(1));
        let install_burst_f = f64::from(install_rpm.max(1));
        Self {
            global: Mutex::new(TokenBucket {
                tokens: global_burst_f,
                last_refill: now,
            }),
            per_install: Mutex::new(HashMap::new()),
            global_rps: f64::from(global_rps.max(1)),
            global_burst: global_burst_f,
            install_rps: install_burst_f / 60.0,
            install_burst: install_burst_f,
        }
    }

    /// Consumes one token from the global ingress bucket before decompressing a request body.
    pub fn allow_global(&self) -> bool {
        self.allow_global_at(Instant::now())
    }

    /// Consumes one token from the per-`install_id` bucket after schema validation.
    pub fn allow_install(&self, install_id: &str) -> bool {
        self.allow_install_at(install_id, Instant::now())
    }

    pub(in crate::model::rate_limit) fn allow_global_at(&self, now: Instant) -> bool {
        let mut guard = self
            .global
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        take_token(&mut guard, self.global_rps, self.global_burst, now)
    }

    pub(in crate::model::rate_limit) fn allow_install_at(
        &self,
        install_id: &str,
        now: Instant,
    ) -> bool {
        let mut guard = self
            .per_install
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if guard.len() >= MAX_TRACKED_INSTALLS && !guard.contains_key(install_id) {
            guard.retain(|_, bucket| {
                now.saturating_duration_since(bucket.last_refill) < STALE_BUCKET_TTL
            });
            if guard.len() >= MAX_TRACKED_INSTALLS {
                guard.clear();
            }
        }

        let bucket = guard
            .entry(install_id.to_string())
            .or_insert_with(|| TokenBucket {
                tokens: self.install_burst,
                last_refill: now,
            });
        take_token(bucket, self.install_rps, self.install_burst, now)
    }
}

fn take_token(bucket: &mut TokenBucket, refill_per_sec: f64, capacity: f64, now: Instant) -> bool {
    let elapsed = now
        .saturating_duration_since(bucket.last_refill)
        .as_secs_f64();
    bucket.tokens = (bucket.tokens + elapsed * refill_per_sec).min(capacity);
    bucket.last_refill = now;
    if bucket.tokens >= 1.0 {
        bucket.tokens -= 1.0;
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::RateLimiter;

    #[test]
    fn enforces_global_burst_and_refill() {
        let limiter = RateLimiter::new(2, 2, 10);
        let t0 = Instant::now();
        assert!(limiter.allow_global_at(t0));
        assert!(limiter.allow_global_at(t0));
        assert!(!limiter.allow_global_at(t0));
        assert!(limiter.allow_global_at(t0 + Duration::from_secs(1)));
    }

    #[test]
    fn enforces_per_install_limit_independently() {
        let limiter = RateLimiter::new(100, 100, 2);
        let t0 = Instant::now();
        assert!(limiter.allow_install_at("install-a", t0));
        assert!(limiter.allow_install_at("install-a", t0));
        assert!(!limiter.allow_install_at("install-a", t0));
        assert!(limiter.allow_install_at("install-b", t0));
    }
}
