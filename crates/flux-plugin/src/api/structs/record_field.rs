//! A field of a `records` setting.

use serde_json::Value;

use crate::manifest::RecordFieldKind;

/// A field of a `records` setting.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordField {
    pub key: String,
    pub title: String,
    pub kind: RecordFieldKind,
    /// A new record's value.
    pub default: Value,
}
