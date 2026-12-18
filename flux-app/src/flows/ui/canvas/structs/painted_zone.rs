use gpui::Hsla;

use crate::flows::view::geometry::Rect;

/// Precomputed zone geometry for canvas painting (`rect` on screen, `world` in the flow).
#[derive(Clone)]
pub(in crate::flows::ui) struct PaintedZone {
    pub id: String,
    pub rect: Rect,
    pub world: Rect,
    pub color: Hsla,
    pub title: String,
    pub selected: bool,
    /// Screen x where the title strip starts: the frame's left edge, or further right when another
    /// group's title already sits there (a group made inside a template group shares its top edge).
    pub title_left: f32,
}
