use gpui::{Bounds, Hitbox, PaintQuad, Pixels, Point, ShapedLine};

/// The column of the visible lines.
#[derive(Default)]
pub struct BlamePaint {
    pub(in crate::ui::blame) quads: Vec<PaintQuad>,
    /// The labels, where they start, and the edge they are cut at.
    pub(in crate::ui::blame) labels: Vec<(ShapedLine, Point<Pixels>, Pixels)>,
    pub(in crate::ui::blame) hitbox: Option<Hitbox>,
    /// The column: a line scrolled half out of view is cut at its edge.
    pub(in crate::ui::blame) bounds: Option<Bounds<Pixels>>,
}
