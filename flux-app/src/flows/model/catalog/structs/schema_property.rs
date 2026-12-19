use crate::flows::model::catalog::SchemaValueKind;

/// One structured parameter parsed from a plugin tool or trigger JSON schema (`properties`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SchemaProperty {
    pub name: String,
    /// The property's `title`, untranslated (API 0.9: "Chat" on a tool's target argument).
    pub title: String,
    pub description: String,
    pub kind: SchemaValueKind,
    pub required: bool,
    pub enum_values: Vec<String>,
}
