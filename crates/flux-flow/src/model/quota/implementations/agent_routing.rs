//! The limits router: the first enabled, ready agent allowed in the country and above its
//! reserve wins; otherwise the most actionable pause reason.

use flux_agent::AgentId;

use crate::api::{AgentDirectory, LimitsProvider, PowerProvider, RegionProvider, RegionVerdict};
use crate::event::PauseReason;
use crate::model::quota::{
    ActiveCounts, LimitCheck, QuotaDecision, ResourceBudgets, check_limits_against_reserve,
    check_system_resources,
};
use crate::model::{AgentCandidate, QuotaRouterConfig, WorkKind};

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
