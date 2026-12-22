use gpui::{Entity, Subscription};
use serde_json::Value;

use crate::view::catalog::SchemaValueKind;
use flux_base::input::TextInput;

/// One schema-driven parameter editor for a plugin trigger or plugin tool action.
pub(in crate::ui) struct ParamEditorField {
    pub name: String,
    pub description: String,
    pub kind: SchemaValueKind,
    pub required: bool,
    pub input: Entity<TextInput>,
    /// Original JSON value & initial formatted text so untouched parameters preserve exact types
    /// and empty optional keys until explicitly edited.
    pub(in crate::ui::editor) original: Option<Value>,
    pub(in crate::ui::editor) initial_text: String,
    pub(in crate::ui::editor) _sub: Subscription,
}
