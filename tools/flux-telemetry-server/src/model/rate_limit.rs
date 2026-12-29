//! Ephemeral in-memory rate limiting (global + per-install_id, zero IP tracking).

mod structs {
    pub(super) mod rate_limiter;
    pub(super) mod token_bucket;
}

mod implementations {
    mod rate_limiter;
}

pub use structs::rate_limiter::RateLimiter;
