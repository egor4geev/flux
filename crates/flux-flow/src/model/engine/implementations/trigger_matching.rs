//! Whether an event reaches a trigger node: its `settings.filter`, and the trigger settings
//! used when a flow has none.

use serde_json::Value;

use crate::model::{PausePolicy, TriggerConfig};
use crate::template::lookup_path;

/// Whether a trigger's `settings.filter` names `target` explicitly: an entry whose value is the
/// target or an array holding it. A bound or private event reaches only such triggers.
pub(in crate::model::engine) fn filter_names_target(
    settings: &Value,
    target: Option<&str>,
) -> bool {
    let (Some(filter), Some(target)) = (
        settings.get("filter").and_then(Value::as_object),
        target.filter(|t| !t.is_empty()),
    ) else {
        return false;
    };
    filter.values().any(|expected| match expected {
        Value::String(value) => value == target,
        Value::Array(values) => values.iter().any(|v| v.as_str() == Some(target)),
        _ => false,
    })
}

/// Evaluates optional `settings.filter` criteria on a trigger node (e.g.
/// `settings: { "filter": { "chat_id": "chat-A", "task.queue": ["FLUX", "BE"] } }`).
pub(in crate::model::engine) fn matches_trigger_settings(
    settings: &Value,
    payload: &Value,
) -> bool {
    let Some(filter) = settings.get("filter").and_then(Value::as_object) else {
        return true;
    };
    for (field, expected) in filter {
        let Some(actual) = lookup_path(payload, field) else {
            return false;
        };
        let matched = match expected {
            Value::Array(options) => options.contains(actual),
            other => actual == other,
        };
        if !matched {
            return false;
        }
    }
    true
}

pub(in crate::model::engine) fn fallback_trigger_config() -> TriggerConfig {
    TriggerConfig {
        plugin_id: String::new(),
        trigger_id: String::new(),
        settings: Value::Null,
        filter_self: true,
        stale_after_secs: crate::model::DEFAULT_STALE_AFTER_SECS,
        coalesce_key_path: None,
        pause_policy: PausePolicy::QueueAndRun,
        output_port: "out".into(),
    }
}
