use gpui::SharedString;

use crate::ui::form::Input;

pub(in crate::ui::form) struct Field {
    pub(in crate::ui::form) key: String,
    pub(in crate::ui::form) label: SharedString,
    /// The key of the checkbox that enables the field.
    pub(in crate::ui::form) enabled_by: Option<String>,
    pub(in crate::ui::form) input: Input,
}
