use std::time::{Duration, Instant};

use flux_agent::{AgentId, RateLimits};
use gpui::App;

use crate::agents::model::store::LatestLimits;
use crate::agents::services::store::save_cached_limits;

/// Newest limits for a specific agent.
#[allow(dead_code)]
pub fn limits_for<'a>(agent_id: &str, cx: &'a App) -> Option<&'a RateLimits> {
    latest_limits_for(agent_id, cx).map(|(_, limits)| limits)
}

/// Newest limits for `agent_id` and when they came.
pub(crate) fn latest_limits_for<'a>(
    agent_id: &str,
    cx: &'a App,
) -> Option<(Instant, &'a RateLimits)> {
    let (at, limits) = cx.try_global::<LatestLimits>()?.0.get(agent_id)?;
    Some((*at, limits))
}

/// Seeds cached limits from disk with a stale timestamp so they render immediately while still
/// triggering a fresh background fetch once the region check allows.
pub(in crate::agents::model::store) fn seed_cached_limits(
    agent_id: AgentId,
    limits: RateLimits,
    cx: &mut App,
) {
    let stale = Instant::now()
        .checked_sub(Duration::from_secs(120))
        .unwrap_or_else(Instant::now);
    let mut map = cx
        .try_global::<LatestLimits>()
        .map(|g| g.0.clone())
        .unwrap_or_default();
    map.insert(agent_id, (stale, limits));
    cx.set_global(LatestLimits(map));
}

/// Publishes new limits for `agent_id`: every window and remote plugin sees them.
pub(crate) fn report_limits_for(agent_id: AgentId, limits: RateLimits, cx: &mut App) {
    save_cached_limits(agent_id.as_str(), &limits);
    let mut map = cx
        .try_global::<LatestLimits>()
        .map(|g| g.0.clone())
        .unwrap_or_default();
    map.insert(agent_id, (Instant::now(), limits));
    cx.set_global(LatestLimits(map));
}
