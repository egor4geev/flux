use gpui::Entity;

use crate::base::ui::input::TextInput;

/// The field's line: text (or placeholder), selection, cursor.
pub(in crate::base::ui::input) struct InputElement {
    pub(in crate::base::ui::input) input: Entity<TextInput>,
}
