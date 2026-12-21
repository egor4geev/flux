use flux_agent::{LimitStatus, RateLimits};
use flux_plugin::claude_remote::{Limits, RegionState, RemoteProject, UsageGroup};
use gpui::App;

use crate::agents::model::hub::{open_project_roots, recent_projects, seconds};
use crate::base::region_guard::{self, Verdict};

pub(in crate::agents::model::hub) fn remote_limits(
    agent: &str,
    agent_name: &str,
    limits: &RateLimits,
) -> Limits {
    let window = |window: &Option<flux_agent::LimitWindow>| {
        window.map(|window| {
            (
                crate::agents::percent(window.utilization).min(100) as u8,
                seconds(window.resets_at),
            )
        })
    };
    Limits {
        agent: agent.to_string(),
        agent_name: agent_name.to_string(),
        five_hour: window(&limits.five_hour),
        seven_day: window(&limits.seven_day),
        rejected: limits.status == LimitStatus::Rejected,
        groups: limits
            .groups
            .iter()
            .map(|g| UsageGroup {
                name: g.name.clone(),
                five_hour: window(&g.five_hour),
                seven_day: window(&g.seven_day),
            })
            .collect(),
    }
}

pub(in crate::agents::model::hub) fn region_state(cx: &App) -> RegionState {
    let name = crate::base::agent_registry::default_factory(cx)
        .descriptor()
        .name
        .clone();
    verdict_to_region(region_guard::verdict(cx), &name)
}

pub(in crate::agents::model::hub) fn region_state_for(agent_id: &str, cx: &App) -> RegionState {
    let name = crate::base::agent_registry::descriptor(agent_id, cx)
        .map(|d| d.name)
        .unwrap_or_else(|| agent_id.to_string());
    verdict_to_region(region_guard::verdict_for(agent_id, cx), &name)
}

fn verdict_to_region(verdict: Verdict, agent_name: &str) -> RegionState {
    match verdict.refusal() {
        Some(refusal) => RegionState::Blocked {
            country: refusal.country.clone().unwrap_or_default(),
            message: refusal.message_for(agent_name),
        },
        None if matches!(verdict, Verdict::Checking) => RegionState::Checking,
        None => RegionState::Allowed,
    }
}

/// The projects open in windows, then the recent ones.
pub(in crate::agents::model::hub) fn projects(cx: &App) -> Vec<RemoteProject> {
    let open = open_project_roots(cx);
    let recent = recent_projects();
    crate::agents::services::hub::projects_with_recent(open, recent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    #[test]
    fn limits_in_percent_and_groups() {
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_900_000_000);
        let limits = RateLimits {
            status: LimitStatus::Rejected,
            five_hour: Some(flux_agent::LimitWindow {
                utilization: 0.494,
                resets_at: at,
            }),
            seven_day: None,
            groups: vec![flux_agent::LimitGroup {
                name: "Gemini Models".into(),
                description: None,
                five_hour: Some(flux_agent::LimitWindow {
                    utilization: 0.625,
                    resets_at: at,
                }),
                seven_day: None,
            }],
        };
        assert_eq!(
            remote_limits("gemini", "Gemini", &limits),
            Limits {
                agent: "gemini".into(),
                agent_name: "Gemini".into(),
                five_hour: Some((49, 1_900_000_000)),
                seven_day: None,
                rejected: true,
                groups: vec![flux_plugin::claude_remote::UsageGroup {
                    name: "Gemini Models".into(),
                    five_hour: Some((63, 1_900_000_000)),
                    seven_day: None,
                }],
            }
        );
    }
}
