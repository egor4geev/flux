//! Smart subscription-limits refresh scheduling, reset-boundary expiration, and live-session reuse.

use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use flux_agent::{AgentFactory, AgentId, LimitWindow, RateLimits, Status};
use flux_base::settings;
use gpui::{App, AppContext, Context, Entity};

use crate::api::AgentStoreEvent;
use crate::model::store::{
    AgentStore, CliState, RefreshDecision, latest_limits_entry_for, report_limits_for,
};
use crate::session::AgentSession;

/// How long cached limits count as fresh on startup, region-change, and console-open checks.
const LIMITS_FRESH_TTL: Duration = Duration::from_secs(60);

/// Periodic background refresh interval while the window is open.
const LIMITS_POLL_INTERVAL: Duration = Duration::from_secs(150);

/// Cooldown protecting manual click-to-refresh against accidental rapid repeat clicks.
const LIMITS_MANUAL_COOLDOWN: Duration = Duration::from_secs(5);

/// Failsafe timeout clearing `limits_in_flight` if a live connection never replies.
const LIVE_IN_FLIGHT_TIMEOUT: Duration = Duration::from_secs(20);

/// Buffer added past `resets_at` so the upstream server has rotated its window before we query.
const RESET_GRACE: Duration = Duration::from_secs(2);

/// Floor on timer sleep duration so crossed resets cannot busy-loop while a fetch is running.
const MIN_TIMER_DELAY: Duration = Duration::from_secs(5);

fn all_windows(limits: &RateLimits) -> impl Iterator<Item = LimitWindow> + '_ {
    limits.five_hour.into_iter().chain(limits.seven_day).chain(
        limits
            .groups
            .iter()
            .flat_map(|group| group.five_hour.into_iter().chain(group.seven_day)),
    )
}

/// True when any active quota window's `resets_at` has passed since `fetched_wall`.
pub(in crate::model::store) fn limits_expired(
    limits: &RateLimits,
    fetched_wall: SystemTime,
    now: SystemTime,
) -> bool {
    all_windows(limits).any(|w| {
        w.resets_at > SystemTime::UNIX_EPOCH && w.resets_at <= now && fetched_wall < w.resets_at
    })
}

/// Earliest wait until a quota window crosses its reset boundary (plus [`RESET_GRACE`]), or
/// `Some(Duration::ZERO)` if a window already crossed since `fetched_wall`.
pub(in crate::model::store) fn next_reset_wait(
    limits: &RateLimits,
    fetched_wall: SystemTime,
    now: SystemTime,
) -> Option<Duration> {
    all_windows(limits)
        .filter(|w| w.resets_at > SystemTime::UNIX_EPOCH)
        .filter_map(|w| {
            if w.resets_at <= now {
                (fetched_wall < w.resets_at).then_some(Duration::ZERO)
            } else {
                let until = w.resets_at.duration_since(now).unwrap_or_default();
                Some(until.saturating_add(RESET_GRACE))
            }
        })
        .min()
}

/// Optimal sleep duration before the next background limits check: at most
/// [`LIMITS_POLL_INTERVAL`], waking shortly after any upcoming `resets_at`, and floored at
/// [`MIN_TIMER_DELAY`] to prevent busy-looping while a refresh is completing.
pub(in crate::model::store) fn next_refresh_delay(
    entries: &[(Instant, SystemTime, &RateLimits)],
    now_mono: Instant,
    now_wall: SystemTime,
) -> Duration {
    let mut delay = LIMITS_POLL_INTERVAL;
    for &(fetched_at, fetched_wall, limits) in entries {
        let age = now_mono.saturating_duration_since(fetched_at);
        if age < LIMITS_POLL_INTERVAL {
            delay = delay.min(LIMITS_POLL_INTERVAL - age);
        }
        if let Some(reset_wait) = next_reset_wait(limits, fetched_wall, now_wall) {
            delay = delay.min(reset_wait);
        }
    }
    delay.clamp(MIN_TIMER_DELAY, LIMITS_POLL_INTERVAL)
}

/// Pure decision policy for whether and how to refresh subscription limits for one agent.
///
/// `snapshot` is `Some((age, expired))` when cached limits exist.
#[allow(clippy::too_many_arguments)]
pub(in crate::model::store) fn decide_limits_refresh(
    in_flight: bool,
    enabled: bool,
    supports_rate_limits: bool,
    region_allowed: bool,
    has_live_session: bool,
    snapshot: Option<(Duration, bool)>,
    force: bool,
    ttl: Duration,
) -> RefreshDecision {
    if in_flight || !enabled || !supports_rate_limits || !region_allowed {
        return RefreshDecision::Skip;
    }
    if let Some((age, expired)) = snapshot {
        let min_age = if force { LIMITS_MANUAL_COOLDOWN } else { ttl };
        if !expired && age < min_age {
            return RefreshDecision::Skip;
        }
    }
    if has_live_session {
        RefreshDecision::FetchLive
    } else {
        RefreshDecision::FetchStandalone
    }
}

impl AgentStore {
    /// Starts the lightweight periodic timer that keeps limits fresh and catches window resets
    /// while the user is idle. Skipped in scenario runs with static fixtures.
    pub(in crate::model::store) fn start_limits_timer(&mut self, cx: &mut Context<Self>) {
        if std::env::var_os("FLUX_SCENARIO").is_some() {
            return;
        }
        self._limits_timer = Some(cx.spawn(async move |store, cx| {
            loop {
                let delay = store
                    .read_with(cx, |store, cx| store.next_limits_delay(cx))
                    .unwrap_or(LIMITS_POLL_INTERVAL);
                cx.background_executor().timer(delay).await;
                let alive = store.update(cx, |store, cx| {
                    store.refresh_stale_limits_with_ttl(LIMITS_POLL_INTERVAL, cx);
                });
                if alive.is_err() {
                    break;
                }
            }
        }));
    }

    /// Triggers limit refreshes for every enabled ready agent whose limits are missing, stale, or
    /// past a reset boundary.
    pub(in crate::model::store) fn fetch_limits_for_ready_agents(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.refresh_stale_limits_with_ttl(LIMITS_FRESH_TTL, cx);
    }

    /// Refreshes subscription limits for `agent_id` when missing, stale, or past a reset boundary.
    pub(in crate::model::store) fn maybe_fetch_limits_for(
        &mut self,
        agent_id: &str,
        cx: &mut Context<Self>,
    ) {
        self.refresh_agent_limits(agent_id, false, LIMITS_FRESH_TTL, cx);
    }

    /// Handles a [`SessionEvent::Limits`](crate::session::SessionEvent::Limits) notification from
    /// a live session: clears any in-flight marker and publishes the new snapshot globally.
    pub(in crate::model::store) fn on_session_limits(
        &mut self,
        session: &Entity<AgentSession>,
        cx: &mut Context<Self>,
    ) {
        let (agent_id, limits) = {
            let s = session.read(cx);
            (s.agent_id().clone(), s.model().limits.clone())
        };
        self.note_limits_arrived(agent_id.as_str(), cx);
        if let Some(limits) = limits {
            report_limits_for(agent_id, limits, cx);
        }
    }

    /// Clears any in-flight refresh state for `agent_id` once fresh limits arrive.
    pub(in crate::model::store) fn note_limits_arrived(
        &mut self,
        agent_id: &str,
        cx: &mut Context<Self>,
    ) {
        let was_in_flight = self.limits_in_flight.remove(agent_id);
        self._limits_fetches.remove(agent_id);
        if was_in_flight {
            cx.emit(AgentStoreEvent::Changed);
            cx.notify();
        }
    }

    /// Refreshes limits for every ready agent whose snapshot is older than [`LIMITS_FRESH_TTL`] or
    /// crossed a window reset boundary (e.g. when opening the Agents console).
    pub fn refresh_limits_if_stale(&mut self, cx: &mut Context<Self>) {
        self.refresh_stale_limits_with_ttl(LIMITS_FRESH_TTL, cx);
    }

    /// Manually refreshes limits for `agent_id`, respecting [`LIMITS_MANUAL_COOLDOWN`] and
    /// in-flight deduplication.
    pub fn refresh_limits_now(&mut self, agent_id: &str, cx: &mut Context<Self>) {
        if !self.is_agent_ready(agent_id) {
            return;
        }
        self.refresh_agent_limits(agent_id, true, LIMITS_FRESH_TTL, cx);
    }

    /// True while a live or standalone limits fetch for `agent_id` is in flight.
    pub fn is_refreshing_limits(&self, agent_id: &str) -> bool {
        self.limits_in_flight.contains(agent_id)
    }

    fn next_limits_delay(&self, cx: &App) -> Duration {
        let now_mono = Instant::now();
        let now_wall = SystemTime::now();
        let entries: Vec<(Instant, SystemTime, &RateLimits)> = self
            .agent_states
            .iter()
            .filter(|(id, state)| {
                matches!(state.cli, CliState::Ready { .. })
                    && settings::agent_config(id, cx).enabled
                    && flux_base::region_guard::verdict_for(id, cx).allows()
            })
            .filter_map(|(id, _)| {
                let entry = latest_limits_entry_for(id, cx)?;
                Some((entry.fetched_at, entry.fetched_wall, &entry.limits))
            })
            .collect();
        next_refresh_delay(&entries, now_mono, now_wall)
    }

    fn refresh_stale_limits_with_ttl(&mut self, ttl: Duration, cx: &mut Context<Self>) {
        let ready_ids: Vec<String> = self
            .agent_states
            .iter()
            .filter(|(_, state)| matches!(state.cli, CliState::Ready { .. }))
            .map(|(id, _)| id.clone())
            .collect();
        for id in ready_ids {
            self.refresh_agent_limits(&id, false, ttl, cx);
        }
    }

    fn live_limits_session(&self, agent_id: &str, cx: &App) -> Option<Entity<AgentSession>> {
        let matches_agent = |session: &&Entity<AgentSession>| {
            let s = session.read(cx);
            s.agent_id().as_str() == agent_id && s.can_fetch_limits_live()
        };
        self.sessions
            .iter()
            .rev()
            .filter(matches_agent)
            .find(|session| matches!(session.read(cx).model().status, Status::Idle))
            .or_else(|| self.sessions.iter().rev().find(matches_agent))
            .cloned()
    }

    fn refresh_agent_limits(
        &mut self,
        agent_id: &str,
        force: bool,
        ttl: Duration,
        cx: &mut Context<Self>,
    ) {
        let enabled = settings::agent_config(agent_id, cx).enabled;
        let Some(factory) = flux_base::agent_registry::factory(agent_id, cx) else {
            return;
        };
        let supports_rate_limits = factory.capabilities().rate_limits;
        let region_allowed = flux_base::region_guard::verdict_for(agent_id, cx).allows();
        let live_session = self.live_limits_session(agent_id, cx);
        let now_wall = SystemTime::now();
        let snapshot = latest_limits_entry_for(agent_id, cx).map(|entry| {
            (
                entry.fetched_at.elapsed(),
                limits_expired(&entry.limits, entry.fetched_wall, now_wall),
            )
        });
        match decide_limits_refresh(
            self.limits_in_flight.contains(agent_id),
            enabled,
            supports_rate_limits,
            region_allowed,
            live_session.is_some(),
            snapshot,
            force,
            ttl,
        ) {
            RefreshDecision::Skip => {}
            RefreshDecision::FetchLive => {
                if let Some(session) = live_session
                    && session.read(cx).request_live_limits()
                {
                    self.start_live_limits_wait(agent_id, cx);
                    return;
                }
                self.start_standalone_limits_fetch(agent_id, factory, cx);
            }
            RefreshDecision::FetchStandalone => {
                self.start_standalone_limits_fetch(agent_id, factory, cx);
            }
        }
    }

    fn start_live_limits_wait(&mut self, agent_id: &str, cx: &mut Context<Self>) {
        self.limits_in_flight.insert(agent_id.to_string());
        cx.emit(AgentStoreEvent::Changed);
        cx.notify();
        let id_done = agent_id.to_string();
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LIVE_IN_FLIGHT_TIMEOUT).await;
            let _ = this.update(cx, |this, cx| {
                let removed = this.limits_in_flight.remove(&id_done);
                this._limits_fetches.remove(&id_done);
                if removed {
                    cx.emit(AgentStoreEvent::Changed);
                    cx.notify();
                }
            });
        });
        self._limits_fetches.insert(agent_id.to_string(), task);
    }

    fn start_standalone_limits_fetch(
        &mut self,
        agent_id: &str,
        factory: Arc<dyn AgentFactory>,
        cx: &mut Context<Self>,
    ) {
        self.limits_in_flight.insert(agent_id.to_string());
        cx.emit(AgentStoreEvent::Changed);
        cx.notify();
        let id = AgentId::from(agent_id);
        let id_done = agent_id.to_string();
        let agent_settings = flux_base::agent_registry::agent_settings(agent_id, cx);
        let task = cx.spawn(async move |this, cx| {
            let fetched = cx
                .background_spawn(async move { factory.fetch_limits(&agent_settings) })
                .await;
            let _ = this.update(cx, |this, cx| {
                let removed = this.limits_in_flight.remove(&id_done);
                this._limits_fetches.remove(&id_done);
                if removed {
                    cx.emit(AgentStoreEvent::Changed);
                    cx.notify();
                }
            });
            if let Ok(Some(limits)) = fetched {
                let _ = cx.update(|cx| report_limits_for(id, limits, cx));
            }
        });
        self._limits_fetches.insert(agent_id.to_string(), task);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_agent::{LimitGroup, LimitStatus};

    fn window(resets_at: SystemTime) -> LimitWindow {
        LimitWindow {
            utilization: 0.42,
            resets_at,
        }
    }

    fn limits_with(
        five_hour: Option<SystemTime>,
        seven_day: Option<SystemTime>,
        group_five: Option<SystemTime>,
        group_seven: Option<SystemTime>,
    ) -> RateLimits {
        let groups = if group_five.is_some() || group_seven.is_some() {
            vec![LimitGroup {
                name: "Models".into(),
                description: None,
                five_hour: group_five.map(window),
                seven_day: group_seven.map(window),
            }]
        } else {
            Vec::new()
        };
        RateLimits {
            status: LimitStatus::Allowed,
            five_hour: five_hour.map(window),
            seven_day: seven_day.map(window),
            groups,
        }
    }

    #[test]
    fn decision_respects_ttl_in_flight_live_session_and_manual_cooldown() {
        let ttl = LIMITS_FRESH_TTL;
        // Missing snapshot fetches live if available, otherwise standalone.
        assert_eq!(
            decide_limits_refresh(false, true, true, true, true, None, false, ttl),
            RefreshDecision::FetchLive
        );
        assert_eq!(
            decide_limits_refresh(false, true, true, true, false, None, false, ttl),
            RefreshDecision::FetchStandalone
        );

        // Fresh snapshot skips; stale or expired snapshot fetches.
        assert_eq!(
            decide_limits_refresh(
                false,
                true,
                true,
                true,
                true,
                Some((Duration::from_secs(30), false)),
                false,
                ttl,
            ),
            RefreshDecision::Skip
        );
        assert_eq!(
            decide_limits_refresh(
                false,
                true,
                true,
                true,
                true,
                Some((Duration::from_secs(60), false)),
                false,
                ttl,
            ),
            RefreshDecision::FetchLive
        );
        assert_eq!(
            decide_limits_refresh(
                false,
                true,
                true,
                true,
                false,
                Some((Duration::from_secs(10), true)),
                false,
                ttl,
            ),
            RefreshDecision::FetchStandalone
        );

        // In-flight deduplicates both automatic and forced refreshes.
        assert_eq!(
            decide_limits_refresh(true, true, true, true, true, None, false, ttl),
            RefreshDecision::Skip
        );
        assert_eq!(
            decide_limits_refresh(true, true, true, true, true, None, true, ttl),
            RefreshDecision::Skip
        );

        // Disabled, unsupported, or region-blocked always skip.
        assert_eq!(
            decide_limits_refresh(false, false, true, true, true, None, true, ttl),
            RefreshDecision::Skip
        );
        assert_eq!(
            decide_limits_refresh(false, true, false, true, true, None, true, ttl),
            RefreshDecision::Skip
        );
        assert_eq!(
            decide_limits_refresh(false, true, true, false, true, None, true, ttl),
            RefreshDecision::Skip
        );
    }

    #[test]
    fn manual_refresh_respects_cooldown_unless_expired() {
        let ttl = LIMITS_FRESH_TTL;
        assert_eq!(
            decide_limits_refresh(
                false,
                true,
                true,
                true,
                true,
                Some((Duration::from_secs(4), false)),
                true,
                ttl,
            ),
            RefreshDecision::Skip
        );
        assert_eq!(
            decide_limits_refresh(
                false,
                true,
                true,
                true,
                true,
                Some((Duration::from_secs(5), false)),
                true,
                ttl,
            ),
            RefreshDecision::FetchLive
        );
        assert_eq!(
            decide_limits_refresh(
                false,
                true,
                true,
                true,
                false,
                Some((Duration::from_secs(2), true)),
                true,
                ttl,
            ),
            RefreshDecision::FetchStandalone
        );
    }

    #[test]
    fn limits_expired_checks_five_hour_seven_day_and_group_windows() {
        let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let fetched = base;
        let reset = base + Duration::from_secs(60);

        // Before reset -> not expired.
        let five = limits_with(Some(reset), None, None, None);
        assert!(!limits_expired(
            &five,
            fetched,
            base + Duration::from_secs(59)
        ));

        // At or past reset, fetched before reset -> expired.
        assert!(limits_expired(&five, fetched, reset));
        assert!(limits_expired(
            &five,
            fetched,
            reset + Duration::from_secs(10)
        ));

        // Fetched at or after reset -> not expired (avoids re-fetch loop on stale server clock).
        assert!(!limits_expired(
            &five,
            reset,
            reset + Duration::from_secs(10)
        ));
        assert!(!limits_expired(
            &five,
            reset + Duration::from_secs(1),
            reset + Duration::from_secs(10)
        ));

        // UNIX_EPOCH sentinel is never expired.
        let epoch = limits_with(Some(SystemTime::UNIX_EPOCH), None, None, None);
        assert!(!limits_expired(&epoch, SystemTime::UNIX_EPOCH, base));

        // 7-day and group windows also trigger expiration.
        let seven = limits_with(None, Some(reset), None, None);
        assert!(limits_expired(&seven, fetched, reset));
        let group_five = limits_with(None, None, Some(reset), None);
        assert!(limits_expired(&group_five, fetched, reset));
        let group_seven = limits_with(None, None, None, Some(reset));
        assert!(limits_expired(&group_seven, fetched, reset));
    }

    #[test]
    fn next_reset_wait_and_refresh_delay_wake_shortly_after_reset() {
        let now_mono = Instant::now();
        let now_wall = SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000);
        let fetched_wall = now_wall - Duration::from_secs(30);

        // Empty list falls back to periodic poll interval.
        assert_eq!(
            next_refresh_delay(&[], now_mono, now_wall),
            LIMITS_POLL_INTERVAL
        );

        // Upcoming reset in 40 s -> wakes at 40 s + RESET_GRACE (42 s).
        let soon = limits_with(
            Some(now_wall + Duration::from_secs(40)),
            Some(now_wall + Duration::from_secs(86_400)),
            None,
            None,
        );
        assert_eq!(
            next_reset_wait(&soon, fetched_wall, now_wall),
            Some(Duration::from_secs(40) + RESET_GRACE)
        );
        assert_eq!(
            next_refresh_delay(&[(now_mono, fetched_wall, &soon)], now_mono, now_wall),
            Duration::from_secs(40) + RESET_GRACE
        );

        // Already crossed reset since fetched_wall -> next_reset_wait is 0, delay floored at 5 s.
        let crossed = limits_with(Some(now_wall - Duration::from_secs(5)), None, None, None);
        assert_eq!(
            next_reset_wait(&crossed, fetched_wall, now_wall),
            Some(Duration::ZERO)
        );
        assert_eq!(
            next_refresh_delay(&[(now_mono, fetched_wall, &crossed)], now_mono, now_wall),
            MIN_TIMER_DELAY
        );

        // Already fetched after that passed reset -> ignored, uses normal poll interval.
        assert_eq!(next_reset_wait(&crossed, now_wall, now_wall), None);
        assert_eq!(
            next_refresh_delay(&[(now_mono, now_wall, &crossed)], now_mono, now_wall),
            LIMITS_POLL_INTERVAL
        );

        // Group reset closer than top-level reset wins.
        let group_soon = limits_with(
            Some(now_wall + Duration::from_secs(3_600)),
            None,
            Some(now_wall + Duration::from_secs(20)),
            None,
        );
        assert_eq!(
            next_refresh_delay(&[(now_mono, fetched_wall, &group_soon)], now_mono, now_wall),
            Duration::from_secs(20) + RESET_GRACE
        );
    }
}
