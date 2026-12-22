//! Subscription usage queries over a live Claude Code connection: initial startup retries,
//! explicit refreshes, and debounced post-turn updates.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use flux_agent::factory::AgentEvent;
use futures::channel::mpsc as async_mpsc;
use futures::executor::block_on;

use crate::model::factory::{ConnectionState, lock};
use crate::process::Process;
use crate::protocol::HostRequest;
use crate::translate::ClaudeTranslator;

/// Retry delays when `get_usage` initially returns `rate_limits: null` right after startup.
pub(in crate::model::factory) const USAGE_RETRY_BACKOFF: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(3),
];

/// Minimum interval between automatic post-turn `get_usage` requests on one connection.
const POST_TURN_LIMITS_COOLDOWN: Duration = Duration::from_secs(15);

/// Skip an automatic post-turn `get_usage` if the CLI just delivered a limits event.
const RECENT_LIMITS_EVENT_WINDOW: Duration = Duration::from_secs(5);

/// Records that fresh limits just arrived on this connection.
pub(in crate::model::factory) fn note_limits_event(state: &Mutex<ConnectionState>) {
    lock(state).last_limits_event = Some(Instant::now());
}

fn should_fetch_post_turn(
    last_fetch: Option<Instant>,
    last_event: Option<Instant>,
    now: Instant,
) -> bool {
    if last_fetch.is_some_and(|at| now.saturating_duration_since(at) < POST_TURN_LIMITS_COOLDOWN) {
        return false;
    }
    if last_event.is_some_and(|at| now.saturating_duration_since(at) < RECENT_LIMITS_EVENT_WINDOW) {
        return false;
    }
    true
}

/// Polls `get_usage` right after `initialize` with progressive backoff until limits arrive.
pub(in crate::model::factory) fn fetch_initial_usage(
    process: &Process,
    state: &Mutex<ConnectionState>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
) {
    for attempt in 0..=USAGE_RETRY_BACKOFF.len() {
        if events_tx.is_closed() {
            return;
        }
        if attempt > 0 {
            thread::sleep(USAGE_RETRY_BACKOFF[attempt - 1]);
        }
        if events_tx.is_closed() {
            return;
        }
        let answer = process.request(&HostRequest::GetUsage);
        match block_on(answer) {
            Ok(Ok(response)) => {
                if let Some(event) = ClaudeTranslator::translate_usage(&response) {
                    note_limits_event(state);
                    let _ = events_tx.unbounded_send(event);
                    return;
                }
            }
            _ => return,
        }
    }
}

/// Sends a single `get_usage` request over a live connection without post-turn debouncing.
pub(in crate::model::factory) fn spawn_usage_fetch(
    process: Arc<Process>,
    state: Arc<Mutex<ConnectionState>>,
    events_tx: async_mpsc::UnboundedSender<AgentEvent>,
) {
    lock(&state).last_limits_fetch = Some(Instant::now());
    spawn_usage_thread(process, state, events_tx);
}

/// Sends a debounced post-turn `get_usage` request on the live connection.
pub(in crate::model::factory) fn spawn_post_turn_usage_fetch(
    process: &Arc<Process>,
    state: &Arc<Mutex<ConnectionState>>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
) {
    {
        let mut guard = lock(state);
        let now = Instant::now();
        if !should_fetch_post_turn(guard.last_limits_fetch, guard.last_limits_event, now) {
            return;
        }
        guard.last_limits_fetch = Some(now);
    }
    spawn_usage_thread(process.clone(), state.clone(), events_tx.clone());
}

fn spawn_usage_thread(
    process: Arc<Process>,
    state: Arc<Mutex<ConnectionState>>,
    events_tx: async_mpsc::UnboundedSender<AgentEvent>,
) {
    let rx = process.request(&HostRequest::GetUsage);
    let _ = thread::Builder::new()
        .name("claude-usage".into())
        .spawn(move || {
            if let Ok(Ok(response)) = block_on(rx)
                && let Some(event) = ClaudeTranslator::translate_usage(&response)
            {
                note_limits_event(&state);
                let _ = events_tx.unbounded_send(event);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_turn_fetch_respects_fetch_cooldown_and_recent_event_window() {
        let now = Instant::now();
        assert!(should_fetch_post_turn(None, None, now));

        let recent_fetch = now.checked_sub(Duration::from_secs(10));
        if let Some(at) = recent_fetch {
            assert!(!should_fetch_post_turn(Some(at), None, now));
        }
        assert!(should_fetch_post_turn(
            Some(now),
            None,
            now + POST_TURN_LIMITS_COOLDOWN
        ));
        assert!(!should_fetch_post_turn(
            None,
            Some(now),
            now + Duration::from_secs(4)
        ));
        assert!(should_fetch_post_turn(
            None,
            Some(now),
            now + RECENT_LIMITS_EVENT_WINDOW
        ));
    }
}
