use flux_plugin::manifest::RecordField;
use serde_json::Value;

/// Selects records and their initial expansion when the page fills its fields on the UI thread.
pub(in crate::plugins) fn record_rows(value: &Value) -> (Vec<&Value>, bool) {
    let records: Vec<&Value> = value.as_array().into_iter().flatten().collect();
    // A single record shows its fields at once; more — their names.
    let expanded = records.len() == 1;
    (records, expanded)
}

/// Resolves a field against its manifest default on the UI thread before creating its input.
pub(in crate::plugins) fn record_value<'a>(field: &'a RecordField, record: &'a Value) -> &'a Value {
    record
        .get(&field.key)
        .filter(|value| field.kind.fits(value))
        .unwrap_or(&field.default)
}

/// A name from a field's value: its first line, trimmed; none when empty.
pub(in crate::plugins) fn record_title(value: &Value) -> Option<String> {
    let line = value.as_str()?.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_single_record_starts_expanded() {
        assert_eq!(record_rows(&Value::Null), (vec![], false));
        let one = serde_json::json!([{"id": 1}]);
        assert_eq!(record_rows(&one), (vec![&one[0]], true));
        let two = serde_json::json!([{}, {}]);
        assert_eq!(record_rows(&two), (vec![&two[0], &two[1]], false));
    }

    #[test]
    fn missing_or_incompatible_fields_use_the_default() {
        let field = RecordField {
            key: "on".into(),
            title: "On".into(),
            kind: flux_plugin::manifest::RecordFieldKind::Bool,
            default: Value::Bool(true),
        };
        assert_eq!(record_value(&field, &serde_json::json!({})), &field.default);
        assert_eq!(
            record_value(&field, &serde_json::json!({"on": 0})),
            &field.default
        );
        assert_eq!(
            record_value(&field, &serde_json::json!({"on": false})),
            &Value::Bool(false)
        );
    }

    #[test]
    fn a_record_is_named_by_the_first_line_of_its_text() {
        assert_eq!(
            record_title(&Value::String("  Take to Work \nmore".into())),
            Some("Take to Work".to_string())
        );
        assert_eq!(record_title(&Value::String("   ".into())), None);
        assert_eq!(record_title(&Value::String(String::new())), None);
        assert_eq!(record_title(&Value::Bool(true)), None);
    }
}
