use gpui::{Bounds, Pixels, Point};

use crate::input::LineLayout;

pub(in crate::ui::input) struct InputLayout {
    pub(in crate::ui::input) line: LineLayout,
    /// Screen point of the start of the text (accounting for the offset).
    pub(in crate::ui::input) origin: Point<Pixels>,
    pub(in crate::ui::input) bounds: Bounds<Pixels>,
}
