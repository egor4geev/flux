use gpui::Entity;

use crate::ui::input::TextInput;

/// The field's line: text (or placeholder), selection, cursor.
pub(in crate::ui::input) struct InputElement {
    pub(in crate::ui::input) input: Entity<TextInput>,
}
