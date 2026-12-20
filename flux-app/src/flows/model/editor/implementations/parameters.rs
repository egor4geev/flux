use serde_json::Value;

use crate::flows::model::catalog::SchemaValueKind;

pub(in crate::flows) fn format_param_value(val: &Value) -> String {
    match val {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

pub(in crate::flows) fn parse_param_value(raw: &str, kind: SchemaValueKind) -> Value {
    let trimmed = raw.trim();
    // Preserve template placeholders verbatim even for integer/boolean schema fields.
    if trimmed.contains("{{") && trimmed.contains("}}") {
        return Value::String(raw.to_string());
    }
    match kind {
        SchemaValueKind::String => Value::String(raw.to_string()),
        SchemaValueKind::Integer => trimmed
            .parse::<i64>()
            .map(Value::from)
            .unwrap_or_else(|_| Value::String(raw.to_string())),
        SchemaValueKind::Number => trimmed
            .parse::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map(Value::Number)
            .unwrap_or_else(|| Value::String(raw.to_string())),
        SchemaValueKind::Boolean => match trimmed.to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" => Value::Bool(true),
            "false" | "0" | "no" => Value::Bool(false),
            _ => Value::String(raw.to_string()),
        },
        SchemaValueKind::Json => {
            serde_json::from_str(trimmed).unwrap_or_else(|_| Value::String(raw.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn param_value_preserves_template_placeholders_on_numeric_fields() {
        assert_eq!(
            parse_param_value("42", SchemaValueKind::Integer),
            Value::from(42)
        );
        assert_eq!(
            parse_param_value("{{trigger.limit}}", SchemaValueKind::Integer),
            Value::String("{{trigger.limit}}".into())
        );
        assert_eq!(
            parse_param_value("true", SchemaValueKind::Boolean),
            Value::Bool(true)
        );
    }

    #[test]
    fn format_param_value_keeps_strings_unquoted_and_serializes_objects() {
        assert_eq!(format_param_value(&Value::Null), "");
        assert_eq!(format_param_value(&Value::from("42")), "42");
        assert_eq!(
            format_param_value(&serde_json::json!({"n": 2})),
            r#"{"n":2}"#
        );
    }
}
