//! An agent's 5h and 7d limit windows against its reserve.

use std::time::UNIX_EPOCH;

use flux_agent::{LimitStatus, LimitWindow, RateLimits};

use crate::model::AgentCandidate;
use crate::model::quota::LimitCheck;

/// Evaluates `limits` against `candidate`'s reserves at `now_unix`.
/// Any cached window whose `resets_at <= now_unix` has already rolled over and is treated as reset
/// so stale `LatestLimits` snapshots never stall or spin after the window reset passes.
pub(in crate::model::quota) fn check_limits_against_reserve(
    limits: &RateLimits,
    candidate: &AgentCandidate,
    now_unix: u64,
) -> LimitCheck {
    let five_hour_active = limits
        .five_hour
        .as_ref()
        .filter(|w| !window_has_reset(w, now_unix));
    let seven_day_active = limits
        .seven_day
        .as_ref()
        .filter(|w| !window_has_reset(w, now_unix));

    if limits.status == LimitStatus::Rejected {
        // If every recorded window has already passed `resets_at`, allow a probe/run instead of
        // spinning forever on a stale Rejected snapshot.
        let active_reset = earliest_active_reset(five_hour_active, seven_day_active);
        if active_reset.is_some() || (limits.five_hour.is_none() && limits.seven_day.is_none()) {
            return LimitCheck::Exhausted {
                resets_at_unix: active_reset,
            };
        }
    }

    let mut blocking_reset: Option<u64> = None;

    if let Some(win) = five_hour_active
        && !window_above_reserve(win, candidate.reserve_5h_pct)
    {
        blocking_reset = window_unix(win);
    }

    if let Some(reserve_7d) = candidate.reserve_7d_pct
        && let Some(win) = seven_day_active
        && !window_above_reserve(win, reserve_7d)
    {
        let reset = window_unix(win);
        blocking_reset = match (blocking_reset, reset) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (Some(a), None) | (None, Some(a)) => Some(a),
            (None, None) => None,
        };
        return LimitCheck::Exhausted {
            resets_at_unix: blocking_reset,
        };
    }

    if blocking_reset.is_some()
        || five_hour_active.is_some_and(|w| !window_above_reserve(w, candidate.reserve_5h_pct))
    {
        return LimitCheck::Exhausted {
            resets_at_unix: blocking_reset,
        };
    }

    LimitCheck::Allowed
}

fn window_has_reset(win: &LimitWindow, now_unix: u64) -> bool {
    window_unix(win).is_some_and(|resets_at| resets_at <= now_unix)
}

fn earliest_active_reset(a: Option<&LimitWindow>, b: Option<&LimitWindow>) -> Option<u64> {
    let a = a.and_then(window_unix);
    let b = b.and_then(window_unix);
    match (a, b) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    }
}

/// Returns `true` when remaining quota in `win` is strictly above `reserve_pct` (keeping the
/// manual reserve untouched). Uses a tiny float epsilon so `0.75` with `reserve = 25` cleanly
/// evaluates as at-or-below reserve (`false`).
pub fn window_above_reserve(win: &LimitWindow, reserve_pct: u8) -> bool {
    let used = win.utilization.clamp(0.0, 1.0);
    let max_used = (100u8.saturating_sub(reserve_pct.min(100))) as f32 / 100.0;
    // Allow when used is strictly below max_used (with tiny epsilon for IEEE 754 representation).
    const EPS: f32 = 1e-5;
    used + EPS < max_used
}

fn window_unix(win: &LimitWindow) -> Option<u64> {
    win.resets_at
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    fn win(utilization: f32, resets_at_secs: u64) -> LimitWindow {
        LimitWindow {
            utilization,
            resets_at: UNIX_EPOCH + Duration::from_secs(resets_at_secs),
        }
    }

    #[test]
    fn reserve_boundary_stops_at_exact_cap() {
        // Reserve 25% -> cap 75% utilization.
        assert!(window_above_reserve(&win(0.749, 1000), 25));
        assert!(!window_above_reserve(&win(0.75, 1000), 25));
        assert!(!window_above_reserve(&win(0.80, 1000), 25));

        // Reserve 0% -> allowed up to <100%, blocked at 100%.
        assert!(window_above_reserve(&win(0.99, 1000), 0));
        assert!(!window_above_reserve(&win(1.0, 1000), 0));

        // Reserve 100% -> never allowed.
        assert!(!window_above_reserve(&win(0.0, 1000), 100));
    }
}
