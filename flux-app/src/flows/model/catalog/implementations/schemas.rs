use std::collections::HashSet;

use gpui::App;
use serde_json::{Map, Value, json};

use crate::flows::model::catalog::{SchemaProperty, SchemaValueKind, installed_plugin_entries};

/// Loads structured JSON-schema properties for a plugin's `[[tools]]` action.
pub(crate) fn load_tool_schema_properties(
    plugin_id: &str,
    tool_name: &str,
    cx: &App,
) -> Vec<SchemaProperty> {
    for entry in installed_plugin_entries(cx) {
        if entry.id() == plugin_id
            && let Some(tool) = entry.manifest.tools.iter().find(|t| t.name == tool_name)
        {
            let Some(schema_path) = tool.schema.as_deref() else {
                return Vec::new();
            };
            let Some(bytes) = entry.files.read(schema_path) else {
                return Vec::new();
            };
            return parse_json_schema_properties(&bytes);
        }
    }
    Vec::new()
}

/// Loads structured JSON-schema properties for a plugin's `[[triggers]]` settings, if declared.
pub(crate) fn load_trigger_schema_properties(
    plugin_id: &str,
    trigger_id: &str,
    cx: &App,
) -> Vec<SchemaProperty> {
    for entry in installed_plugin_entries(cx) {
        if entry.id() == plugin_id
            && let Some(trig) = entry.manifest.triggers.iter().find(|t| t.id == trigger_id)
        {
            let Some(schema_path) = trig.settings_schema.as_deref() else {
                return Vec::new();
            };
            let Some(bytes) = entry.files.read(schema_path) else {
                return Vec::new();
            };
            return parse_json_schema_properties(&bytes);
        }
    }
    Vec::new()
}

/// Loads the fields of a plugin trigger's events (`payload-schema`), if declared: what
/// `{{trigger.<field>}}` holds in its workflows.
pub(crate) fn load_trigger_payload_properties(
    plugin_id: &str,
    trigger_id: &str,
    cx: &App,
) -> Vec<SchemaProperty> {
    for entry in installed_plugin_entries(cx) {
        if entry.id() == plugin_id
            && let Some(trig) = entry.manifest.triggers.iter().find(|t| t.id == trigger_id)
        {
            let Some(schema_path) = trig.payload_schema.as_deref() else {
                return Vec::new();
            };
            let Some(bytes) = entry.files.read(schema_path) else {
                return Vec::new();
            };
            return parse_json_schema_properties(&bytes);
        }
    }
    Vec::new()
}

/// Parses `"properties"` and `"required"` from a standard JSON Schema object file.
pub(crate) fn parse_json_schema_properties(bytes: &[u8]) -> Vec<SchemaProperty> {
    let Ok(root) = serde_json::from_slice::<Value>(bytes) else {
        return Vec::new();
    };
    let required: HashSet<String> = root
        .get("required")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let Some(props) = root.get("properties").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut out: Vec<SchemaProperty> = props
        .iter()
        .map(|(name, spec)| {
            let kind = match spec.get("type").and_then(Value::as_str) {
                Some("integer") => SchemaValueKind::Integer,
                Some("number") => SchemaValueKind::Number,
                Some("boolean") => SchemaValueKind::Boolean,
                Some("string") => SchemaValueKind::String,
                _ => SchemaValueKind::Json,
            };
            let description = spec
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let enum_values = spec
                .get("enum")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let title = spec
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            SchemaProperty {
                name: name.clone(),
                title,
                description,
                kind,
                required: required.contains(name),
                enum_values,
            }
        })
        .collect();
    // Required fields first, then alphabetical for stable predictable Inspector layout.
    out.sort_by(|a, b| {
        b.required
            .cmp(&a.required)
            .then_with(|| a.name.cmp(&b.name))
    });
    out
}

/// Builds sensible starter JSON arguments for a newly dropped plugin tool block.
pub(in crate::flows::model::catalog) fn default_tool_arguments(
    plugin_id: &str,
    tool_name: &str,
    props: &[SchemaProperty],
) -> (Value, Option<String>) {
    match (plugin_id, tool_name) {
        ("flux.fluxgram", "send_message") => (
            json!({
                "chat": "{{trigger.chat}}",
                "text": "{{approved.text}}",
                "reply_to": "{{trigger.message_id}}",
            }),
            Some("text".to_string()),
        ),
        ("flux.fluxgram", "add_reaction") => (
            json!({
                "chat": "{{trigger.chat}}",
                "message_id": "{{trigger.message_id}}",
                "emoji": "👀",
            }),
            None,
        ),
        ("flux.yandex", "add_comment") => (
            json!({
                "key": "{{trigger.key}}",
                "text": "{{approved.text}}",
            }),
            Some("text".to_string()),
        ),
        ("flux.yandex", "transition_task") => (
            json!({
                "key": "{{trigger.key}}",
                "transition": "inReview",
                "comment": "{{last.text}}",
            }),
            Some("comment".to_string()),
        ),
        _ => {
            let mut map = Map::new();
            let mut draft = None;
            for prop in props {
                if prop.name == "text" || prop.name == "comment" || prop.name == "body" {
                    draft.get_or_insert_with(|| prop.name.clone());
                }
                if prop.required {
                    let placeholder = match prop.kind {
                        SchemaValueKind::Boolean => Value::Bool(false),
                        SchemaValueKind::Integer => Value::from(0),
                        SchemaValueKind::Number => Value::from(0.0),
                        SchemaValueKind::String => {
                            if prop.name == "text" || prop.name == "body" {
                                Value::String("{{last.text}}".into())
                            } else {
                                Value::String(format!("{{{{trigger.{}}}}}", prop.name))
                            }
                        }
                        SchemaValueKind::Json => Value::Object(Map::new()),
                    };
                    map.insert(prop.name.clone(), placeholder);
                }
            }
            (Value::Object(map), draft)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tool_schema_properties_with_required_first() {
        let raw = br#"{
          "type": "object",
          "properties": {
            "reply_to": { "type": "string", "description": "Reply id" },
            "chat": { "type": "string", "description": "Chat key" },
            "limit": { "type": "integer", "description": "Max count" },
            "text": { "type": "string", "description": "Message body" }
          },
          "required": ["chat", "text"]
        }"#;
        let props = parse_json_schema_properties(raw);
        let names: Vec<&str> = props.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["chat", "text", "limit", "reply_to"]);
        assert!(props[0].required);
        assert!(props[1].required);
        assert!(!props[2].required);
        assert_eq!(props[2].kind, SchemaValueKind::Integer);
    }
}
