use gpui::{PaintQuad, Pixels, Point, ShapedLine};

use crate::editor::element::LineLayout;

pub(in crate::base::ui::input) struct InputPrepaint {
    pub(in crate::base::ui::input) line: LineLayout,
    /// Placeholder instead of empty text.
    pub(in crate::base::ui::input) placeholder: Option<ShapedLine>,
    pub(in crate::base::ui::input) origin: Point<Pixels>,
    pub(in crate::base::ui::input) selection: Option<PaintQuad>,
    pub(in crate::base::ui::input) cursor: Option<PaintQuad>,
}
