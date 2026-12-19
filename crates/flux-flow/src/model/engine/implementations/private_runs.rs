//! Private runs (plugin API 0.9): which runs, targets and approvals are private, and what of
//! them the journal keeps.

use serde_json::Value;

use crate::event::{EventScope, RunLogEntry, StepIoRecord, TriggerEvent, safe_summary};
use crate::model::engine::RunExecution;
use crate::model::{Flow, NodeKind};

/// Whether a run of `flow` for `event` is private (plugin API 0.9): the event is, or the flow is
/// bound to a private target.
pub(in crate::model::engine) fn is_private_run(flow: &Flow, event: &TriggerEvent) -> bool {
    flow.private || event.scope == EventScope::Private
}

/// Whether `target` is listed in `flow.private_targets`.
pub(in crate::model::engine) fn is_private_target(flow: &Flow, target: Option<&str>) -> bool {
    target
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .is_some_and(|t| flow.private_targets.iter().any(|p| p == t))
}

/// Whether an approval card produced during `ctx` for `target` must be kept private (routed only to
/// its owning plugin, never shown with draft text in Pulse or remote watchers).
///
/// In a mixed flow that binds both a hidden chat (`flow.private_targets`) and a regular chat, a
/// run triggered by the regular chat that never touched a private target produces a normal
/// approval for the regular chat — preventing it from being dropped by FluxGram (`hidden:` only)
/// while also hidden from Pulse.
pub(in crate::model::engine) fn is_private_approval(
    ctx: &RunExecution,
    target: Option<&str>,
) -> bool {
    if !ctx.private {
        return false;
    }
    if ctx.event.scope == EventScope::Private || ctx.touched_private_target {
        return true;
    }
    if ctx.flow.private_targets.is_empty() {
        return true;
    }
    target.map(str::trim).is_none_or(|t| t.is_empty()) || is_private_target(&ctx.flow, target)
}

/// Returns the `plugin_id` of a `PluginAction` or `Trigger` node in `flow` that explicitly binds
/// `target` (matching [`Flow::binds_target`]), preferring action nodes over triggers.
pub(in crate::model::engine) fn plugin_binding_target(flow: &Flow, target: &str) -> Option<String> {
    let target = target.trim();
    if target.is_empty() {
        return None;
    }
    for node in &flow.nodes {
        if let NodeKind::PluginAction(cfg) = &node.kind
            && cfg
                .target_arg_field
                .as_deref()
                .and_then(|field| cfg.arguments_template.get(field))
                .and_then(Value::as_str)
                .is_some_and(|v| v.trim() == target)
        {
            return Some(cfg.plugin_id.clone());
        }
    }
    for node in &flow.nodes {
        if let NodeKind::Trigger(cfg) = &node.kind
            && cfg
                .settings
                .get("filter")
                .and_then(Value::as_object)
                .is_some_and(|filter| {
                    filter.values().any(|value| match value {
                        Value::String(v) => v.trim() == target,
                        Value::Array(values) => values
                            .iter()
                            .any(|v| v.as_str().is_some_and(|v| v.trim() == target)),
                        _ => false,
                    })
                })
        {
            return Some(cfg.plugin_id.clone());
        }
    }
    None
}

/// A private run's summary: the event's label as the plugin gave it (masked by the plugin), never
/// anything rendered from the run; the journal shows the status next to it.
pub(in crate::model::engine) fn private_summary(label: &str) -> String {
    let label = safe_summary(label);
    if label.is_empty() {
        "Private run".to_string()
    } else {
        label
    }
}

/// A private run's journal entry: no sessions (no «Chat ↗»), marked private.
pub(in crate::model::engine) fn privatize_entry(entry: RunLogEntry) -> RunLogEntry {
    RunLogEntry {
        agent_id: None,
        session_id: None,
        agent_steps: Vec::new(),
        private: true,
        ..entry
    }
}

/// Drops a private run's step payloads: nodes, timing, ports and RAM-only error messages stay,
/// while step input and output are wiped (`RunIoSnapshot` is never persisted to disk).
pub(in crate::model::engine) fn mask_private_steps(steps: &mut [StepIoRecord]) {
    for step in steps {
        step.input = Value::Null;
        step.output = Value::Null;
    }
}
