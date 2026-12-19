use gpui::SharedString;

use crate::plugins::ui::form::Input;

pub(in crate::plugins::ui::form) struct Field {
    pub(in crate::plugins::ui::form) key: String,
    pub(in crate::plugins::ui::form) label: SharedString,
    /// The key of the checkbox that enables the field.
    pub(in crate::plugins::ui::form) enabled_by: Option<String>,
    pub(in crate::plugins::ui::form) input: Input,
}
