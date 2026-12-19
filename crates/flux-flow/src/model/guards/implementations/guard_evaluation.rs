//! The guard check of an event: staleness on arrival, the context key, dedup, self-echo,
//! cooldown, streak, quiet hours and the node's condition.

use serde_json::Value;

use crate::api::Clock;
use crate::event::TriggerEvent;
use crate::model::guards::{GuardOutcome, GuardReject, GuardTracker, evaluate_condition};
use crate::model::{FlowId, GuardConfig, TriggerConfig};
use crate::template::lookup_path;

/// Checks whether an event is stale on arrival (e.g. arrived while Flux was closed or laptop slept).
pub fn is_stale_on_arrival(trigger: &TriggerConfig, event: &TriggerEvent, now_unix: u64) -> bool {
    trigger.stale_after_secs > 0
        && now_unix.saturating_sub(event.created_at_unix) > trigger.stale_after_secs
}

/// Resolves the context key used for coalescing, cooldown, and streak tracking.
pub fn resolve_context_key(
    flow_id: &FlowId,
    trigger: &TriggerConfig,
    event: &TriggerEvent,
) -> String {
    if let Some(path) = &trigger.coalesce_key_path
        && let Some(value) = lookup_path(&event.payload, path)
    {
        let key = crate::template::value_to_string(value);
        if !key.trim().is_empty() {
            return key;
        }
    }
    if let Some(origin) = &event.origin_target
        && !origin.trim().is_empty()
    {
        return origin.clone();
    }
    flow_id.as_str().to_string()
}

/// Evaluates a `Guard` node against the current run context and tracker.
pub fn evaluate_guard(
    guard: &GuardConfig,
    flow_id: &FlowId,
    context_key: &str,
    origin_target: Option<&str>,
    variables: &Value,
    tracker: &GuardTracker,
    clock: &dyn Clock,
) -> GuardOutcome {
    let target = origin_target.unwrap_or(context_key);
    if guard.deny_targets.iter().any(|d| d == target) {
        return GuardOutcome::Skip(GuardReject::TargetDenied(target.to_string()));
    }
    if !guard.allow_targets.is_empty() && !guard.allow_targets.iter().any(|a| a == target) {
        return GuardOutcome::Skip(GuardReject::TargetNotAllowed(target.to_string()));
    }

    let now_unix = clock.now_unix_secs();
    if let Err(reject) = tracker.check_limits(
        flow_id,
        context_key,
        guard.cooldown_secs,
        guard.max_streak,
        now_unix,
    ) {
        return GuardOutcome::Skip(reject);
    }

    if let Some(condition) = &guard.condition
        && !evaluate_condition(condition, variables)
    {
        return GuardOutcome::Skip(GuardReject::ConditionNotMet);
    }

    if let Some(quiet) = &guard.quiet_hours {
        let (h, m, s) = clock.local_hms(now_unix);
        if quiet.contains(h, m) {
            let until = quiet.secs_until_end(h, m, s);
            return GuardOutcome::QuietHours {
                ends_at_unix: now_unix.saturating_add(until),
            };
        }
    }

    GuardOutcome::Pass
}
