//! Quota, region, and resource-budget routing (`QuotaRouter` — "Limits and country").
//!
//! Selection rule (ADR-045):
//! 1. System-level budgets are checked first: thermal throttling (`Serious+`), AC power for code
//!    work, free disk space for worktrees (`>= 20 GiB` by default), and active concurrency caps
//!    (max 2 flow runs, max 1 code run).
//! 2. Candidate agents are tried in the node's configured order: the first agent that is enabled,
//!    ready, allowed in the current country, and strictly above its 5h (and optional 7d) reserve
//!    wins. An already-running session never migrates to another agent.
//! 3. If no candidate is eligible, returns [`QuotaDecision::Pause`] with the most actionable
//!    [`PauseReason`] and earliest `resets_at_unix` (when waiting on quota).

use std::time::UNIX_EPOCH;

use flux_agent::{AgentId, LimitStatus, LimitWindow, RateLimits};
use serde::{Deserialize, Serialize};

use crate::event::PauseReason;
use crate::model::{AgentCandidate, QuotaRouterConfig, WorkKind};
use crate::ports::{
    AgentDirectory, LimitsProvider, PowerProvider, RegionProvider, RegionVerdict, ThermalLevel,
};

/// Default optimization and safety budgets (Roadmap → "Оптимизация — с первой части").
pub const DEFAULT_MAX_CONCURRENT_RUNS: usize = 2;
pub const DEFAULT_MAX_CONCURRENT_CODE_RUNS: usize = 1;
pub const DEFAULT_SESSION_IDLE_TIMEOUT_SECS: u64 = 10 * 60;
pub const DEFAULT_MIN_FREE_DISK_BYTES: u64 = 20 * 1024 * 1024 * 1024; // 20 GiB

/// Runtime resource budgets for the flow engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceBudgets {
    /// Maximum simultaneous automation runs (default 2).
    pub max_concurrent_runs: usize,
    /// Maximum simultaneous code-editing automation runs (default 1).
    pub max_concurrent_code_runs: usize,
    /// Close idle reusable agent processes after this many seconds without events (default 600 s).
    pub session_idle_timeout_secs: u64,
    /// Minimum free disk bytes required before creating a git worktree (default 20 GiB).
    pub min_free_disk_bytes: u64,
    /// Pause new code tasks when running on battery power (chat tasks keep running).
    pub pause_code_on_battery: bool,
    /// Pause all new sessions when system thermal state is at or above this threshold.
    pub thermal_pause_at: ThermalLevel,
}

impl Default for ResourceBudgets {
    fn default() -> Self {
        Self {
            max_concurrent_runs: DEFAULT_MAX_CONCURRENT_RUNS,
            max_concurrent_code_runs: DEFAULT_MAX_CONCURRENT_CODE_RUNS,
            session_idle_timeout_secs: DEFAULT_SESSION_IDLE_TIMEOUT_SECS,
            min_free_disk_bytes: DEFAULT_MIN_FREE_DISK_BYTES,
            pause_code_on_battery: true,
            thermal_pause_at: ThermalLevel::Serious,
        }
    }
}

/// Snapshot of currently active runs (excluding the run being admitted if already counted).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ActiveCounts {
    pub total_runs: usize,
    pub code_runs: usize,
}

/// Result of evaluating a `QuotaRouter` node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuotaDecision {
    Selected {
        agent_id: AgentId,
        work_kind: WorkKind,
        output_port: String,
    },
    Pause {
        reason: PauseReason,
        work_kind: WorkKind,
    },
}

/// Checks system-wide resource gates (thermal, battery for code, disk space, concurrency).
pub fn check_system_resources(
    power: &dyn PowerProvider,
    budgets: &ResourceBudgets,
    active: ActiveCounts,
    work_kind: WorkKind,
    requires_worktree: bool,
) -> Option<PauseReason> {
    let state = power.state();
    if state.thermal >= budgets.thermal_pause_at {
        return Some(PauseReason::ThermalThrottling);
    }
    if work_kind == WorkKind::Code && budgets.pause_code_on_battery && !state.on_power {
        return Some(PauseReason::OnBattery);
    }
    if requires_worktree
        && let Some(free) = state.free_disk_bytes
        && free < budgets.min_free_disk_bytes
    {
        return Some(PauseReason::LowDiskSpace {
            available_bytes: free,
            required_bytes: budgets.min_free_disk_bytes,
        });
    }
    if active.total_runs >= budgets.max_concurrent_runs {
        return Some(PauseReason::ConcurrencyLimit { work_kind });
    }
    if work_kind == WorkKind::Code && active.code_runs >= budgets.max_concurrent_code_runs {
        return Some(PauseReason::ConcurrencyLimit {
            work_kind: WorkKind::Code,
        });
    }
    None
}

/// Evaluates `router` for an incoming `trigger_id`.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_quota_router(
    router: &QuotaRouterConfig,
    trigger_id: &str,
    agents: &dyn AgentDirectory,
    limits: &dyn LimitsProvider,
    region: &dyn RegionProvider,
    power: &dyn PowerProvider,
    budgets: &ResourceBudgets,
    active: ActiveCounts,
    now_unix: u64,
) -> QuotaDecision {
    let (work_kind, output_port) = router
        .routes
        .iter()
        .find(|r| r.trigger_id == trigger_id)
        .map(|r| (r.work_kind, r.output_port.clone()))
        .unwrap_or((router.work_kind, router.ok_port.clone()));

    let needs_worktree = router.requires_worktree || work_kind == WorkKind::Code;
    if let Some(reason) = check_system_resources(power, budgets, active, work_kind, needs_worktree)
    {
        return QuotaDecision::Pause { reason, work_kind };
    }

    match select_candidate_agent(&router.agents, agents, limits, region, now_unix) {
        Ok(agent_id) => QuotaDecision::Selected {
            agent_id,
            work_kind,
            output_port,
        },
        Err(reason) => QuotaDecision::Pause { reason, work_kind },
    }
}

/// Selects the first eligible candidate agent or explains why none could be selected.
pub fn select_candidate_agent(
    candidates: &[AgentCandidate],
    agents: &dyn AgentDirectory,
    limits: &dyn LimitsProvider,
    region: &dyn RegionProvider,
    now_unix: u64,
) -> Result<AgentId, PauseReason> {
    let mut saw_quota_exhausted = false;
    let mut earliest_reset: Option<u64> = None;
    let mut saw_region_checking = false;
    let mut blocked_country: Option<Option<String>> = None;

    for candidate in candidates {
        let id = candidate.id();
        if !agents.is_enabled(&id) || !agents.is_ready(&id) {
            continue;
        }
        match region.verdict_for(&id) {
            RegionVerdict::Allowed => {}
            RegionVerdict::Checking => {
                saw_region_checking = true;
                continue;
            }
            RegionVerdict::Blocked { country } => {
                if blocked_country.is_none() {
                    blocked_country = Some(country);
                }
                continue;
            }
        }

        let caps = agents.capabilities(&id);
        if caps.rate_limits
            && let Some(rate_limits) = limits.limits_for(&id)
        {
            match check_limits_against_reserve(&rate_limits, candidate, now_unix) {
                LimitCheck::Allowed => return Ok(id),
                LimitCheck::Exhausted { resets_at_unix } => {
                    saw_quota_exhausted = true;
                    if let Some(ts) = resets_at_unix {
                        earliest_reset = Some(match earliest_reset {
                            Some(prev) => prev.min(ts),
                            None => ts,
                        });
                    }
                    continue;
                }
            }
        }

        return Ok(id);
    }

    // Priority of pause reasons when all candidates failed:
    // 1. Quota exhausted (has a concrete resets_at timer)
    // 2. Region checking (transient, about to resolve)
    // 3. Region blocked (e.g. RU for both Claude & Gemini until route changes)
    // 4. No enabled & ready agent at all
    if saw_quota_exhausted {
        Err(PauseReason::QuotaExhausted {
            resets_at_unix: earliest_reset,
        })
    } else if saw_region_checking {
        Err(PauseReason::RegionChecking)
    } else if let Some(country) = blocked_country {
        Err(PauseReason::RegionBlocked { country })
    } else {
        Err(PauseReason::NoReadyAgent)
    }
}

enum LimitCheck {
    Allowed,
    Exhausted { resets_at_unix: Option<u64> },
}

/// Evaluates `limits` against `candidate`'s reserves at `now_unix`.
/// Any cached window whose `resets_at <= now_unix` has already rolled over and is treated as reset
/// so stale `LatestLimits` snapshots never stall or spin after the window reset passes.
fn check_limits_against_reserve(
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
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;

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
