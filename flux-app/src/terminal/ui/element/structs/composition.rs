use gpui::{PaintQuad, Pixels, Point, ShapedLine};

use crate::terminal::ui::element::Decoration;

/// An IME composition at the cursor: an opaque backdrop, the text, and an underline.
pub(in crate::terminal::ui::element) struct Composition {
    pub(in crate::terminal::ui::element) backdrop: PaintQuad,
    pub(in crate::terminal::ui::element) origin: Point<Pixels>,
    pub(in crate::terminal::ui::element) line: ShapedLine,
    pub(in crate::terminal::ui::element) underline: Decoration,
}
