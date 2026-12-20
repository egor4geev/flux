//! Waiting until an agent is allowed, its notification, its stop flag, its work.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use gpui::{App, EntityId};

use crate::base::api::Gate;
use crate::base::model::region_guard::{Refusal, default_agent_id, global};

/// Whether `agent_id` may go now.
pub fn gate_for(agent_id: &str, fresh: bool, cx: &mut App) -> Gate {
    match global(cx) {
        Some(guard) => guard.update(cx, |guard, cx| guard.gate_for(agent_id, fresh, cx)),
        None => Gate::Go,
    }
}

/// `then` runs on the next answer for `agent_id` (after [`Gate::Wait`]).
pub fn wait_for(
    agent_id: &str,
    cx: &mut App,
    then: impl FnOnce(Result<(), Refusal>, &mut App) + 'static,
) {
    match global(cx) {
        Some(guard) => guard.update(cx, |guard, cx| {
            if let Some(state) = guard.agents.get_mut(agent_id) {
                state.waiters.push(Box::new(then));
            } else {
                cx.defer(move |cx| then(Ok(()), cx));
            }
        }),
        None => then(Ok(()), cx),
    }
}

/// Runs `then` once `agent_id` may go — always deferred so `then` may update the caller's entity.
pub fn when_allowed_for(
    agent_id: &str,
    cx: &mut App,
    then: impl FnOnce(Result<(), Refusal>, &mut App) + 'static,
) {
    match gate_for(agent_id, true, cx) {
        Gate::Go => cx.defer(move |cx| then(Ok(()), cx)),
        Gate::Refuse(refusal) => cx.defer(move |cx| then(Err(refusal), cx)),
        Gate::Wait => wait_for(agent_id, cx, then),
    }
}

/// A stop flag for a one-shot `agent_id` run ([`flux_agent::AgentFactory::ask`]): set when
/// `agent_id` becomes blocked.
pub fn stop_flag_for(agent_id: &str, cx: &mut App) -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));
    if let Some(guard) = global(cx) {
        guard.update(cx, |guard, _| {
            if let Some(state) = guard.agents.get_mut(agent_id) {
                state.stops.retain(|stop| stop.strong_count() > 0);
                state.stops.push(Arc::downgrade(&flag));
            }
        });
    }
    flag
}

/// A stop flag for the default agent's one-shot run.
#[allow(dead_code)]
pub fn stop_flag(cx: &mut App) -> Arc<AtomicBool> {
    let id = default_agent_id(cx);
    stop_flag_for(id.as_str(), cx)
}

/// A session of `agent_id` started or stopped working: the check pace for its route follows.
pub fn note_working_for(agent_id: &str, id: EntityId, working: bool, cx: &mut App) {
    let Some(guard) = global(cx) else {
        return;
    };
    guard.update(cx, |guard, cx| {
        let Some(route) = guard.agents.get(agent_id).map(|s| s.rules.route.clone()) else {
            return;
        };
        let was_working = guard.route_is_working(&route);
        if let Some(state) = guard.agents.get_mut(agent_id) {
            if working {
                state.working.insert(id);
            } else {
                state.working.remove(&id);
            }
        }
        if was_working != guard.route_is_working(&route) {
            guard.schedule_route(&route, cx);
        }
    });
}
