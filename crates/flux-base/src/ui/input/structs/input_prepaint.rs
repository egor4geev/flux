use gpui::{PaintQuad, Pixels, Point, ShapedLine};

use crate::input::LineLayout;

pub(in crate::ui::input) struct InputPrepaint {
    pub(in crate::ui::input) line: LineLayout,
    /// Placeholder instead of empty text.
    pub(in crate::ui::input) placeholder: Option<ShapedLine>,
    pub(in crate::ui::input) origin: Point<Pixels>,
    pub(in crate::ui::input) selection: Option<PaintQuad>,
    pub(in crate::ui::input) cursor: Option<PaintQuad>,
}
