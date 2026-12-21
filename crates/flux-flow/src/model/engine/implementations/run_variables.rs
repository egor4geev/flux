//! The variables of a run: the event's initial values, node outputs, approval results and the
//! agent sessions read back from them.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::event::{AgentStepSession, TriggerEvent};
use crate::model::NodeId;

pub(in crate::model::engine) fn last_session_id(variables: &Value) -> Option<String> {
    if let Some(id) = variables
        .get("last")
        .and_then(|v| v.get("session_id"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        return Some(id.to_string());
    }
    variables
        .get("nodes")
        .and_then(Value::as_object)
        .and_then(|nodes| {
            nodes.values().rev().find_map(|v| {
                v.get("session_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
        })
}

/// The session of every agent step the run took, in path order: an agent node's output carries
/// its agent, session and working folder (a node visited twice gives its last session).
pub(in crate::model::engine) fn agent_step_sessions(
    path: &[NodeId],
    variables: &Value,
) -> Vec<AgentStepSession> {
    let Some(nodes) = variables.get("nodes").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut steps: Vec<AgentStepSession> = Vec::new();
    for node_id in path {
        if steps.iter().any(|s| &s.node_id == node_id) {
            continue;
        }
        let Some(output) = nodes.get(node_id.as_str()) else {
            continue;
        };
        let text = |key: &str| {
            output
                .get(key)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };
        let (Some(agent_id), Some(session_id)) = (text("agent_id"), text("session_id")) else {
            continue;
        };
        steps.push(AgentStepSession {
            node_id: node_id.clone(),
            agent_id,
            session_id,
            cwd: text("cwd").map(PathBuf::from),
        });
    }
    steps
}

pub(in crate::model::engine) fn initial_variables(event: &TriggerEvent) -> Value {
    json!({
        "trigger": event.payload,
        "event": {
            "id": event.event_id,
            "plugin_id": event.plugin_id,
            "trigger_id": event.trigger_id,
            "source": event.source,
            "origin_target": event.origin_target,
            "label": event.label,
            "created_at_unix": event.created_at_unix,
        },
        "nodes": {},
        "last": {},
    })
}

pub(in crate::model::engine) fn set_var(root: &mut Value, key: &str, value: Value) {
    if let Some(obj) = root.as_object_mut() {
        obj.insert(key.to_string(), value);
    }
}

pub(in crate::model::engine) fn set_approved_vars(
    variables: &mut Value,
    effective_text: &str,
    target: &Option<String>,
) {
    set_var(
        variables,
        "approved",
        json!({
            "text": effective_text,
            "target": target,
            "approved_by_human": true,
        }),
    );
    if let Some(last) = variables.get_mut("last").and_then(Value::as_object_mut) {
        last.insert("text".into(), Value::String(effective_text.to_string()));
    } else {
        set_var(variables, "last", json!({ "text": effective_text }));
    }
}

pub(in crate::model::engine) fn set_rejected_vars(variables: &mut Value) {
    set_var(
        variables,
        "approved",
        json!({ "approved_by_human": false, "rejected": true }),
    );
}

pub(in crate::model::engine) fn set_node_output(root: &mut Value, node_id: &NodeId, output: Value) {
    if let Some(obj) = root.as_object_mut() {
        if let Some(nodes) = obj.get_mut("nodes").and_then(Value::as_object_mut) {
            nodes.insert(node_id.as_str().to_string(), output.clone());
        }
        obj.insert("last".to_string(), output);
    }
}
