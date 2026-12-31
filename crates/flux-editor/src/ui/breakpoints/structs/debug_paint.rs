use gpui::{AnyElement, Hitbox, PaintQuad};

use crate::ui::breakpoints::ValuePill;

/// What the debugger shows on the lines on screen, placed.
#[derive(Default)]
pub(in crate::ui) struct DebugPaint {
    /// The breakpoints' place, under the mouse too.
    pub(in crate::ui::breakpoints) slot: Option<Hitbox>,
    /// The signs in it: the breakpoints, the arrow of the line where the program stands, the shadow
    /// of the breakpoint a click would set. Each with its line.
    pub(in crate::ui::breakpoints) signs: Vec<(usize, AnyElement)>,
    /// The background of the line where the program stands, and the stripe at its left edge.
    pub(in crate::ui::breakpoints) line: Option<PaintQuad>,
    pub(in crate::ui::breakpoints) stripe: Option<PaintQuad>,
    pub(in crate::ui::breakpoints) values: Vec<ValuePill>,
}
