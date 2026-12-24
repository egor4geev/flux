//! Values of settings: when two are the same, how one is said in words.

use serde_json::Value;

use crate::i18n::tr;
use crate::model::params::Control;

/// Whether two values mean the same: `1` and `1.0` do, a size read back from an `f32` too.
pub fn same(one: &Value, other: &Value) -> bool {
    match (one, other) {
        (Value::Number(one), Value::Number(other)) => match (one.as_f64(), other.as_f64()) {
            (Some(one), Some(other)) => (one - other).abs() < 1e-4,
            _ => one == other,
        },
        (Value::Array(one), Value::Array(other)) => {
            one.len() == other.len() && one.iter().zip(other).all(|(one, other)| same(one, other))
        }
        (Value::Object(one), Value::Object(other)) => {
            one.len() == other.len()
                && one
                    .iter()
                    .all(|(key, value)| other.get(key).is_some_and(|other| same(value, other)))
        }
        _ => one == other,
    }
}

/// The value as the user knows it: the name of the choice, "on", "12 px", the list's items.
pub(in crate::model::params) fn in_words(control: &Control, value: &Value) -> String {
    let choice = control
        .choices()
        .iter()
        .find(|choice| same(&choice.value, value));
    if let Some(choice) = choice {
        return choice.label.to_string();
    }
    match value {
        Value::Bool(true) => tr("on").to_string(),
        Value::Bool(false) => tr("off").to_string(),
        Value::Null => tr("not set").to_string(),
        Value::String(text) if text.trim().is_empty() => tr("empty").to_string(),
        Value::String(text) => text.clone(),
        Value::Array(items) if items.is_empty() => tr("empty").to_string(),
        Value::Array(items) => items
            .iter()
            .map(|item| in_words(control, item))
            .collect::<Vec<_>>()
            .join(", "),
        Value::Number(number) => match control {
            Control::Number { unit, .. } if !unit.is_empty() => format!("{number} {unit}"),
            _ => number.to_string(),
        },
        Value::Object(_) => value.to_string(),
    }
}
