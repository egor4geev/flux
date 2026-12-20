use gpui::Pixels;

use crate::base::model::prompt_input::field::Row;

/// The rows as drawn, top to bottom: the caret, the mouse, the selection and ↑/↓ work on it.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::base) struct Geometry {
    pub(in crate::base) rows: Vec<Row>,
    pub(in crate::base) line_height: Pixels,
}
