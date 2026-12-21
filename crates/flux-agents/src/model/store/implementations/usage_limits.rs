use std::time::{Duration, Instant, SystemTime};

use flux_agent::{AgentId, RateLimits};
use gpui::App;

use crate::model::store::{CachedLimits, LatestLimits};
use crate::services::store::save_cached_limits;

/// Newest limits for a specific agent.
#[allow(dead_code)]
pub fn limits_for<'a>(agent_id: &str, cx: &'a App) -> Option<&'a RateLimits> {
    latest_limits_for(agent_id, cx).map(|(_, limits)| limits)
}

/// Newest limits for `agent_id` and when they came.
pub fn latest_limits_for<'a>(agent_id: &str, cx: &'a App) -> Option<(Instant, &'a RateLimits)> {
    let entry = latest_limits_entry_for(agent_id, cx)?;
    Some((entry.fetched_at, &entry.limits))
}

/// Full cached limits entry for `agent_id`, including its wall-clock fetch time.
pub(in crate::model::store) fn latest_limits_entry_for<'a>(
    agent_id: &str,
    cx: &'a App,
) -> Option<&'a CachedLimits> {
    cx.try_global::<LatestLimits>()?.0.get(agent_id)
}

/// Seeds cached limits from disk with a stale timestamp so they render immediately while still
/// triggering a fresh background fetch once the region check allows.
pub(in crate::model::store) fn seed_cached_limits(
    agent_id: AgentId,
    limits: RateLimits,
    cx: &mut App,
) {
    let stale_mono = Instant::now()
        .checked_sub(Duration::from_secs(120))
        .unwrap_or_else(Instant::now);
    let stale_wall = SystemTime::now()
        .checked_sub(Duration::from_secs(120))
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let mut map = cx
        .try_global::<LatestLimits>()
        .map(|g| g.0.clone())
        .unwrap_or_default();
    map.insert(
        agent_id,
        CachedLimits {
            fetched_at: stale_mono,
            fetched_wall: stale_wall,
            limits,
        },
    );
    cx.set_global(LatestLimits(map));
}

/// Publishes new limits for `agent_id`: every window and remote plugin sees them.
pub(crate) fn report_limits_for(agent_id: AgentId, limits: RateLimits, cx: &mut App) {
    save_cached_limits(agent_id.as_str(), &limits);
    let mut map = cx
        .try_global::<LatestLimits>()
        .map(|g| g.0.clone())
        .unwrap_or_default();
    map.insert(
        agent_id,
        CachedLimits {
            fetched_at: Instant::now(),
            fetched_wall: SystemTime::now(),
            limits,
        },
    );
    cx.set_global(LatestLimits(map));
}
