use gpui::{Bounds, Hitbox, Hsla, PaintQuad, Path, Pixels};

// --- Markers ---

/// The markers of the visible lines.
#[derive(Default)]
pub struct GutterPaint {
    pub(in crate::editor::ui::git_gutter) quads: Vec<PaintQuad>,
    pub(in crate::editor::ui::git_gutter) wedges: Vec<(Path<Pixels>, Hsla)>,
    pub(in crate::editor::ui::git_gutter) hitboxes: Vec<Hitbox>,
    /// Click areas, and the one under the mouse when the frame was laid out.
    pub(in crate::editor::ui::git_gutter) areas: Vec<Bounds<Pixels>>,
    pub(in crate::editor::ui::git_gutter) hovered: Option<usize>,
}
