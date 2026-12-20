use serde_json::{Map, Value};

use crate::flows::model::editor::format_param_value;

/// Read a target from the raw action JSON while populating the inspector.
pub(in crate::flows) fn action_arg(text: &str, field: &str) -> Option<String> {
    let value: Value = serde_json::from_str(text.trim()).ok()?;
    value.get(field).map(format_param_value)
}

/// Update the raw action JSON when the inspector accepts a target.
pub(in crate::flows) fn with_action_arg(text: &str, field: &str, value: &str) -> String {
    let mut args = serde_json::from_str::<Value>(text.trim())
        .ok()
        .filter(Value::is_object)
        .unwrap_or_else(|| Value::Object(Map::new()));
    if let Some(map) = args.as_object_mut() {
        map.insert(field.to_string(), Value::String(value.to_string()));
    }
    serde_json::to_string(&args).unwrap_or_else(|_| "{}".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn action_pick_keeps_other_arguments_and_recovers_from_invalid_json() {
        let raw = r#"{"limit":3,"chat":"old"}"#;
        let next = with_action_arg(raw, "chat", "{{trigger.chat}}");
        assert_eq!(
            action_arg(&next, "chat").as_deref(),
            Some("{{trigger.chat}}")
        );
        assert_eq!(action_arg(&next, "limit").as_deref(), Some("3"));
        for invalid in ["{", "[]"] {
            assert_eq!(action_arg(invalid, "chat"), None);
            let fixed = with_action_arg(invalid, "chat", "next");
            assert_eq!(
                serde_json::from_str::<Value>(&fixed).unwrap(),
                json!({"chat":"next"})
            );
        }
    }
}
