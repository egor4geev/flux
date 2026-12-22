//! Whether a records value fits its fields.

use serde_json::Value;

use crate::api::RecordField;

/// Whether `value` is a list of records of `fields`: objects whose keys are the fields' and whose
/// values fit them.
pub(in crate::model::manifest) fn records_fit(fields: &[RecordField], value: &Value) -> bool {
    value.as_array().is_some_and(|records| {
        records.iter().all(|record| {
            record.as_object().is_some_and(|record| {
                record.iter().all(|(key, value)| {
                    fields
                        .iter()
                        .find(|field| field.key == *key)
                        .is_some_and(|field| field.kind.fits(value))
                })
            })
        })
    })
}
