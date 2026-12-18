use gpui::{Bounds, Hitbox, PaintQuad, Pixels, Point, ShapedLine};

/// The column of the visible lines.
#[derive(Default)]
pub struct BlamePaint {
    pub(in crate::editor::ui::blame) quads: Vec<PaintQuad>,
    pub(in crate::editor::ui::blame) labels: Vec<(ShapedLine, Point<Pixels>)>,
    pub(in crate::editor::ui::blame) hitbox: Option<Hitbox>,
    /// The column: a line scrolled half out of view is cut at its edge.
    pub(in crate::editor::ui::blame) bounds: Option<Bounds<Pixels>>,
}
