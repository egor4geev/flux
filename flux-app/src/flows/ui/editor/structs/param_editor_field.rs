use gpui::{Entity, Subscription};
use serde_json::Value;

use crate::base::input::TextInput;
use crate::flows::view::catalog::SchemaValueKind;

/// One schema-driven parameter editor for a plugin trigger or plugin tool action.
pub(in crate::flows::ui) struct ParamEditorField {
    pub name: String,
    pub description: String,
    pub kind: SchemaValueKind,
    pub required: bool,
    pub input: Entity<TextInput>,
    /// Original JSON value & initial formatted text so untouched parameters preserve exact types
    /// and empty optional keys until explicitly edited.
    pub(in crate::flows::ui::editor) original: Option<Value>,
    pub(in crate::flows::ui::editor) initial_text: String,
    pub(in crate::flows::ui::editor) _sub: Subscription,
}
