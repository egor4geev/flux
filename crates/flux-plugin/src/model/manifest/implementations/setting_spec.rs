use serde_json::Value;

use crate::model::manifest::{SettingKind, SettingSpec, records_fit};

impl SettingSpec {
    /// Whether `value` is one the setting can have, as the Settings page checks what's typed: a
    /// switch takes true or false, a text field a string, a number a whole number within its
    /// range, a choice one of its options' values, a list strings. The error says what it should
    /// be.
    pub fn check_value(&self, value: &Value) -> Result<(), String> {
        let fits = match &self.kind {
            SettingKind::Bool => value.is_boolean(),
            SettingKind::String => value.is_string(),
            SettingKind::Integer { min, max } => value
                .as_i64()
                .is_some_and(|n| min.is_none_or(|min| n >= min) && max.is_none_or(|max| n <= max)),
            SettingKind::Choice(options) => value
                .as_str()
                .is_some_and(|value| options.iter().any(|option| option.value == value)),
            SettingKind::StringList => value
                .as_array()
                .is_some_and(|items| items.iter().all(Value::is_string)),
            SettingKind::Text => value.is_string(),
            SettingKind::Records(fields) => records_fit(fields, value),
            SettingKind::Secret
            | SettingKind::Button { .. }
            | SettingKind::Status
            | SettingKind::Section => return Err("it has no value".into()),
        };
        if fits {
            return Ok(());
        }
        Err(match &self.kind {
            SettingKind::Bool => "it must be true or false".to_string(),
            SettingKind::String | SettingKind::Text => "it must be a string".to_string(),
            SettingKind::Records(fields) => format!(
                "it must be a list of records with the fields {}",
                fields
                    .iter()
                    .map(|field| format!("\"{}\"", field.key))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            SettingKind::Integer { min, max } => match (min, max) {
                (Some(min), Some(max)) => format!("it must be a whole number from {min} to {max}"),
                (Some(min), None) => format!("it must be a whole number, at least {min}"),
                (None, Some(max)) => format!("it must be a whole number, at most {max}"),
                (None, None) => "it must be a whole number".to_string(),
            },
            SettingKind::Choice(options) => format!(
                "it must be one of {}",
                options
                    .iter()
                    .map(|option| format!("\"{}\"", option.value))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            _ => "it must be a list of strings".to_string(),
        })
    }
}
