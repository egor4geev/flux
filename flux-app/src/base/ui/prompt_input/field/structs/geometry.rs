use gpui::Pixels;

use crate::base::ui::prompt_input::field::Row;

/// The rows as drawn, top to bottom: the caret, the mouse, the selection and ↑/↓ work on it.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::base::ui::prompt_input::field) struct Geometry {
    pub(in crate::base::ui::prompt_input::field) rows: Vec<Row>,
    pub(in crate::base::ui::prompt_input::field) line_height: Pixels,
}
