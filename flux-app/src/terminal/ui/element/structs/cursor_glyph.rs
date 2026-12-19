use gpui::{Pixels, Point, ShapedLine};

/// The text of the cell under a block cursor, drawn over the cursor in the background color.
pub(in crate::terminal::ui::element) struct CursorGlyph {
    pub(in crate::terminal::ui::element) origin: Point<Pixels>,
    pub(in crate::terminal::ui::element) line: ShapedLine,
}
