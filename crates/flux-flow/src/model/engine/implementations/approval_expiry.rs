//! When a pending approval expires.

use crate::model::PausePolicy;

/// Default approval expiration for `QueueAndRun` flows (24 hours) so very old drafts don't send
/// days later; `WaitUntilStaleThenDigest` flows use their `max_wait_secs` (default 30 min).
const DEFAULT_APPROVAL_TTL_SECS: u64 = 24 * 3600;

pub(in crate::model::engine) fn approval_expiry(
    policy: &PausePolicy,
    now_unix: u64,
) -> Option<u64> {
    match policy {
        PausePolicy::WaitUntilStaleThenDigest { max_wait_secs } if *max_wait_secs > 0 => {
            Some(now_unix.saturating_add(*max_wait_secs))
        }
        _ => Some(now_unix.saturating_add(DEFAULT_APPROVAL_TTL_SECS)),
    }
}
