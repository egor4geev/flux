use serde_json::Value;

use crate::model::manifest::RecordFieldKind;

impl RecordFieldKind {
    /// Whether `value` is one the field can have.
    pub fn fits(&self, value: &Value) -> bool {
        match self {
            RecordFieldKind::String | RecordFieldKind::Text | RecordFieldKind::Agent => {
                value.is_string()
            }
            RecordFieldKind::Bool => value.is_boolean(),
            RecordFieldKind::Choice(options) => value
                .as_str()
                .is_some_and(|value| options.iter().any(|option| option.value == value)),
        }
    }
}
