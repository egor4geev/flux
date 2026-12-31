use gpui::{PaintQuad, Pixels, Point, ShapedLine};

/// What the variables of a line hold, after its end.
pub(in crate::ui::breakpoints) struct ValuePill {
    pub(in crate::ui::breakpoints) pill: PaintQuad,
    pub(in crate::ui::breakpoints) text: ShapedLine,
    pub(in crate::ui::breakpoints) origin: Point<Pixels>,
    pub(in crate::ui::breakpoints) height: Pixels,
}
