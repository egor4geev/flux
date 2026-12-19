//! The verdict for an agent: its countries, its routes, the outcome of a check.

use flux_agent::AgentId;
use flux_agent::region::RouteKey;
use gpui::App;

use crate::base::agent_registry;
use crate::base::model::region_guard::{RouteOutcome, Verdict, global};

pub(in crate::base::model::region_guard) fn default_agent_id(cx: &App) -> AgentId {
    agent_registry::default_factory(cx).descriptor().id.clone()
}

/// The verdict for `agent_id` now (`Off` without the guard: tests).
pub fn verdict_for(agent_id: &str, cx: &App) -> Verdict {
    global(cx).map_or(Verdict::Off, |guard| guard.read(cx).verdict_of(agent_id))
}

/// The verdict for the default agent now (`Off` without the guard: tests).
pub fn verdict(cx: &App) -> Verdict {
    let id = default_agent_id(cx);
    verdict_for(id.as_str(), cx)
}

/// Snapshot of `(agent_id, effective_route, verdict)` for every registered agent (for the
/// multi-agent country popover and diagnostics).
#[allow(dead_code)]
pub fn agent_routes(cx: &App) -> Vec<(AgentId, RouteKey, Verdict)> {
    let Some(guard) = global(cx) else {
        return Vec::new();
    };
    let guard = guard.read(cx);
    agent_registry::all_factories(cx)
        .into_iter()
        .map(|factory| {
            let id = factory.descriptor().id.clone();
            let (route, verdict) = match guard.agents.get(&id) {
                Some(state) => (state.rules.route.clone(), state.verdict.clone()),
                None => (RouteKey::Direct, Verdict::Off),
            };
            (id, route, verdict)
        })
        .collect()
}

pub(in crate::base::model::region_guard) fn judge_outcome(
    blocked_countries: &[String],
    outcome: &RouteOutcome,
) -> Verdict {
    match outcome {
        RouteOutcome::Checking => Verdict::Checking,
        RouteOutcome::Answered(Ok(check)) => {
            if blocked_countries.contains(&check.location.country) {
                Verdict::Blocked(check.clone())
            } else {
                Verdict::Allowed(check.clone())
            }
        }
        RouteOutcome::Answered(Err(failure)) => Verdict::Unknown(failure.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::model::region_guard::Check;
    use flux_agent::region::Location;
    use std::time::Instant;

    #[test]
    fn judge_outcome_evaluates_per_agent_country_lists() {
        let check_ru = RouteOutcome::Answered(Ok(Check {
            location: Location {
                country: "RU".into(),
                ip: Some("1.2.3.4".into()),
            },
            at: Instant::now(),
        }));
        assert!(judge_outcome(&["RU".into()], &check_ru).blocks());
        assert!(judge_outcome(&["CN".into()], &check_ru).allows());
    }
}
