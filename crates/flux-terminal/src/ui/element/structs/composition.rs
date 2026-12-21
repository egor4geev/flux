use gpui::{PaintQuad, Pixels, Point, ShapedLine};

use crate::ui::element::Decoration;

/// An IME composition at the cursor: an opaque backdrop, the text, and an underline.
pub(in crate::ui::element) struct Composition {
    pub(in crate::ui::element) backdrop: PaintQuad,
    pub(in crate::ui::element) origin: Point<Pixels>,
    pub(in crate::ui::element) line: ShapedLine,
    pub(in crate::ui::element) underline: Decoration,
}
