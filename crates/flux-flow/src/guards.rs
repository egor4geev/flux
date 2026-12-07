//! Safety guards: event deduplication, anti-loop self-echo filtering, per-target cooldown and
//! streak limiting, stale-event cutoff, quiet hours, and declarative field predicates.

use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::event::TriggerEvent;
use crate::model::{Condition, FlowId, GuardConfig, TriggerConfig};
use crate::ports::Clock;
use crate::template::lookup_path;

/// Maximum number of recent event IDs kept in the deduplication ring.
pub const MAX_DEDUP_ENTRIES: usize = 10_000;

/// Retention horizon for deduplication IDs (14 days, matching the run log).
pub const DEDUP_RETENTION_SECS: u64 = 14 * 24 * 3600;

/// Bounded, persisted deduplication set of processed `event_id`s.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DedupStore {
    entries: VecDeque<(String, u64)>,
}

impl DedupStore {
    pub fn contains(&self, event_id: &str) -> bool {
        self.entries.iter().any(|(id, _)| id == event_id)
    }

    /// Records `event_id` at `now_unix`. Returns `false` if it was already seen.
    pub fn record(&mut self, event_id: String, now_unix: u64) -> bool {
        self.prune(now_unix);
        if self.contains(&event_id) {
            return false;
        }
        if self.entries.len() >= MAX_DEDUP_ENTRIES {
            self.entries.pop_front();
        }
        self.entries.push_back((event_id, now_unix));
        true
    }

    pub fn prune(&mut self, now_unix: u64) {
        let cutoff = now_unix.saturating_sub(DEDUP_RETENTION_SECS);
        while self.entries.front().is_some_and(|(_, ts)| *ts < cutoff) {
            self.entries.pop_front();
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Cooldown & consecutive-reply streak state per `(flow_id, context_key)`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetGuardState {
    pub last_run_unix: Option<u64>,
    pub consecutive_streak: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuardTracker {
    /// Keyed by `"{flow_id}\0{context_key}"` so JSON serialization stays flat and clean.
    targets: BTreeMap<String, TargetGuardState>,
}

impl GuardTracker {
    fn key(flow_id: &FlowId, context_key: &str) -> String {
        format!("{}\u{0000}{}", flow_id.as_str(), context_key)
    }

    pub fn get(&self, flow_id: &FlowId, context_key: &str) -> Option<&TargetGuardState> {
        self.targets.get(&Self::key(flow_id, context_key))
    }

    /// Checks whether `cooldown_secs` or `max_streak` currently blocks `(flow_id, context_key)`.
    pub fn check_limits(
        &self,
        flow_id: &FlowId,
        context_key: &str,
        cooldown_secs: u64,
        max_streak: u32,
        now_unix: u64,
    ) -> Result<(), GuardReject> {
        let Some(state) = self.get(flow_id, context_key) else {
            return Ok(());
        };
        if max_streak > 0 && state.consecutive_streak >= max_streak {
            return Err(GuardReject::MaxStreakReached {
                streak: state.consecutive_streak,
                limit: max_streak,
            });
        }
        if cooldown_secs > 0
            && let Some(last) = state.last_run_unix
        {
            let elapsed = now_unix.saturating_sub(last);
            if elapsed < cooldown_secs {
                return Err(GuardReject::CooldownActive {
                    remaining_secs: cooldown_secs - elapsed,
                });
            }
        }
        Ok(())
    }

    /// Records a completed automated action on `(flow_id, context_key)`.
    pub fn record_action(&mut self, flow_id: &FlowId, context_key: &str, now_unix: u64) {
        let entry = self
            .targets
            .entry(Self::key(flow_id, context_key))
            .or_default();
        entry.last_run_unix = Some(now_unix);
        entry.consecutive_streak = entry.consecutive_streak.saturating_add(1);
    }

    /// Resets the consecutive streak (e.g. when a human replies in the chat/task or user resets it).
    pub fn reset_streak(&mut self, flow_id: &FlowId, context_key: &str) {
        if let Some(entry) = self.targets.get_mut(&Self::key(flow_id, context_key)) {
            entry.consecutive_streak = 0;
        }
    }
}

/// Outcome of evaluating a `Guard` node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardOutcome {
    Pass,
    Skip(GuardReject),
    QuietHours { ends_at_unix: u64 },
}

/// Reason a guard rejected or skipped an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardReject {
    SelfEcho,
    DuplicateEvent,
    TargetDenied(String),
    TargetNotAllowed(String),
    CooldownActive { remaining_secs: u64 },
    MaxStreakReached { streak: u32, limit: u32 },
    ConditionNotMet,
}

impl std::fmt::Display for GuardReject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SelfEcho => write!(f, "filtered own echo (anti-loop)"),
            Self::DuplicateEvent => write!(f, "duplicate event_id"),
            Self::TargetDenied(t) => write!(f, "target '{t}' is on deny list"),
            Self::TargetNotAllowed(t) => write!(f, "target '{t}' is not on allow list"),
            Self::CooldownActive { remaining_secs } => {
                write!(f, "cooldown active ({remaining_secs}s remaining)")
            }
            Self::MaxStreakReached { streak, limit } => {
                write!(f, "max consecutive streak reached ({streak}/{limit})")
            }
            Self::ConditionNotMet => write!(f, "guard condition did not match"),
        }
    }
}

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

/// Evaluates a declarative [`Condition`] tree against `variables`.
pub fn evaluate_condition(condition: &Condition, variables: &Value) -> bool {
    match condition {
        Condition::Equals { field, value } => lookup_path(variables, field) == Some(value),
        Condition::NotEquals { field, value } => lookup_path(variables, field) != Some(value),
        Condition::Contains { field, substring } => lookup_path(variables, field)
            .and_then(Value::as_str)
            .is_some_and(|s| s.to_lowercase().contains(&substring.to_lowercase())),
        Condition::In { field, values } => {
            lookup_path(variables, field).is_some_and(|actual| values.contains(actual))
        }
        Condition::Exists { field } => lookup_path(variables, field).is_some_and(|v| !v.is_null()),
        Condition::All { conditions } => {
            conditions.iter().all(|c| evaluate_condition(c, variables))
        }
        Condition::Any { conditions } => {
            conditions.iter().any(|c| evaluate_condition(c, variables))
        }
        Condition::Not { condition } => !evaluate_condition(condition, variables),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn dedup_store_prunes_old_and_rejects_duplicates() {
        let mut dedup = DedupStore::default();
        assert!(dedup.record("ev-1".into(), 100));
        assert!(!dedup.record("ev-1".into(), 105));
        assert!(dedup.contains("ev-1"));

        // 15 days later -> ev-1 pruned and can be accepted again if ever reused.
        let future = 100 + DEDUP_RETENTION_SECS + 10;
        dedup.prune(future);
        assert!(!dedup.contains("ev-1"));
    }

    #[test]
    fn cooldown_and_streak_track_and_reset() {
        let mut tracker = GuardTracker::default();
        let flow = FlowId::from("tg");
        assert!(tracker.check_limits(&flow, "chat-1", 180, 3, 1000).is_ok());

        tracker.record_action(&flow, "chat-1", 1000);
        assert_eq!(
            tracker.check_limits(&flow, "chat-1", 180, 3, 1050),
            Err(GuardReject::CooldownActive {
                remaining_secs: 130
            })
        );
        assert!(tracker.check_limits(&flow, "chat-1", 180, 3, 1180).is_ok());

        tracker.record_action(&flow, "chat-1", 1200);
        tracker.record_action(&flow, "chat-1", 1400);
        assert_eq!(
            tracker.check_limits(&flow, "chat-1", 180, 3, 2000),
            Err(GuardReject::MaxStreakReached {
                streak: 3,
                limit: 3
            })
        );

        // Other chats are unaffected.
        assert!(tracker.check_limits(&flow, "chat-2", 180, 3, 2000).is_ok());

        // Resetting streak lifts the block.
        tracker.reset_streak(&flow, "chat-1");
        assert!(tracker.check_limits(&flow, "chat-1", 180, 3, 2000).is_ok());
    }

    #[test]
    fn conditions_support_nested_boolean_logic() {
        let vars = json!({
            "trigger": {
                "queue": "FLUX",
                "is_dm": false,
                "text": "Hey @me please check the build"
            }
        });
        let cond = Condition::All {
            conditions: vec![
                Condition::In {
                    field: "trigger.queue".into(),
                    values: vec![json!("FLUX"), json!("BE")],
                },
                Condition::Contains {
                    field: "trigger.text".into(),
                    substring: "BUILD".into(),
                },
                Condition::Not {
                    condition: Box::new(Condition::Equals {
                        field: "trigger.is_dm".into(),
                        value: json!(true),
                    }),
                },
            ],
        };
        assert!(evaluate_condition(&cond, &vars));
    }
}
