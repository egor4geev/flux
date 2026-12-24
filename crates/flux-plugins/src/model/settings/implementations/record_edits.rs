//! The changes of a `records` setting: each gives the whole new list.

use flux_plugin::manifest::RecordField;
use serde_json::{Map, Value};

use crate::model::settings::record_value;

/// The list with another value in a field of the record at `at`. `seen` is the record as it was drawn: a
/// field left while its record was removed or moved must not write into another one.
pub(crate) fn with_field(
    records: &Value,
    at: usize,
    seen: &Value,
    key: &str,
    value: &Value,
) -> Option<Value> {
    let mut list = records.as_array()?.clone();
    let record = list.get_mut(at).filter(|record| *record == seen)?;
    record
        .as_object_mut()?
        .insert(key.to_string(), value.clone());
    Some(Value::Array(list))
}

/// The list with one more record, of the fields' defaults.
pub(crate) fn with_new(records: &Value, fields: &[RecordField]) -> Value {
    let mut list = records.as_array().cloned().unwrap_or_default();
    let record: Map<String, Value> = fields
        .iter()
        .map(|field| (field.key.clone(), field.default.clone()))
        .collect();
    list.push(Value::Object(record));
    Value::Array(list)
}

/// The list without the record at `at`.
pub(crate) fn without(records: &Value, at: usize) -> Option<Value> {
    let mut list = records.as_array()?.clone();
    (at < list.len()).then(|| {
        list.remove(at);
        Value::Array(list)
    })
}

/// The list with the record at `at` one place up (−1) or down (1).
pub(crate) fn moved(records: &Value, at: usize, delta: isize) -> Option<Value> {
    let mut list = records.as_array()?.clone();
    let to = at.checked_add_signed(delta)?;
    (at < list.len() && to < list.len()).then(|| {
        list.swap(at, to);
        Value::Array(list)
    })
}

/// Nothing is typed in the record: its texts are empty (switches and choices don't count).
pub(crate) fn is_empty(record: &Value, fields: &[RecordField]) -> bool {
    use flux_plugin::manifest::RecordFieldKind::{String, Text};
    fields
        .iter()
        .filter(|field| matches!(field.kind, String | Text))
        .all(|field| record_value(field, record) == "")
}

#[cfg(test)]
mod tests {
    use flux_plugin::manifest::RecordFieldKind;
    use serde_json::json;

    use super::*;

    fn fields() -> Vec<RecordField> {
        let field = |key: &str, kind, default| RecordField {
            key: key.into(),
            title: key.into(),
            kind,
            default,
        };
        vec![
            field("name", RecordFieldKind::String, json!("")),
            field("on", RecordFieldKind::Bool, json!(true)),
        ]
    }

    #[test]
    fn a_field_is_written_only_into_its_own_record() {
        let list = json!([{"name": "a"}, {"name": "b"}]);
        let seen = json!({"name": "a"});
        assert_eq!(
            with_field(&list, 0, &seen, "name", &json!("c")),
            Some(json!([{"name": "c"}, {"name": "b"}]))
        );
        // The first one was removed: "b" stands at its place now.
        let left = json!([{"name": "b"}]);
        assert_eq!(with_field(&left, 0, &seen, "name", &json!("c")), None);
        assert_eq!(with_field(&left, 5, &seen, "name", &json!("c")), None);
    }

    #[test]
    fn records_are_added_moved_and_removed() {
        let list = with_new(&Value::Null, &fields());
        assert_eq!(list, json!([{"name": "", "on": true}]));
        let two = json!([1, 2]);
        assert_eq!(moved(&two, 1, -1), Some(json!([2, 1])));
        assert_eq!(moved(&two, 1, 1), None);
        assert_eq!(moved(&two, 0, -1), None);
        assert_eq!(without(&two, 0), Some(json!([2])));
        assert_eq!(without(&two, 2), None);
    }

    #[test]
    fn a_record_with_only_a_switch_is_empty() {
        assert!(is_empty(&json!({"name": "", "on": false}), &fields()));
        assert!(!is_empty(&json!({"name": "Take"}), &fields()));
    }
}
