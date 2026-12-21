use gpui::Pixels;

use crate::model::prompt_input::field::Row;

/// The rows as drawn, top to bottom: the caret, the mouse, the selection and ↑/↓ work on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Geometry {
    pub(crate) rows: Vec<Row>,
    pub(crate) line_height: Pixels,
}
