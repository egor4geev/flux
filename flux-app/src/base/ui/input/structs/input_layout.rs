use gpui::{Bounds, Pixels, Point};

use crate::editor::element::LineLayout;

pub(in crate::base::ui::input) struct InputLayout {
    pub(in crate::base::ui::input) line: LineLayout,
    /// Screen point of the start of the text (accounting for the offset).
    pub(in crate::base::ui::input) origin: Point<Pixels>,
    pub(in crate::base::ui::input) bounds: Bounds<Pixels>,
}
