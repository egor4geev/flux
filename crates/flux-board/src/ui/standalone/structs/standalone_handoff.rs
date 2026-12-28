use std::sync::Arc;

use gpui::{Bounds, Pixels, RenderImage};

/// Origin card geometry and already-decoded snapshot handed off from
/// [`BoardGallery`](crate::ui::gallery::BoardGallery) into
/// [`StandaloneBoard`](crate::ui::standalone::StandaloneBoard) so frame 1 matches the clicked card
/// or preview without placeholder flashes or distortion.
#[derive(Clone, Default)]
pub struct StandaloneHandoff {
    /// Window-space bounds of the source card thumbnail or quick-preview card, if painted.
    pub origin_bounds: Option<Bounds<Pixels>>,
    /// Corner radius of the source surface in logical pixels (preview 13, wall 9, list 6).
    pub origin_radius: f32,
    /// Already-decoded snapshot image from the gallery cache (avoids async decode flicker).
    pub snapshot: Option<Arc<RenderImage>>,
    /// True when `snapshot` is already high-resolution and does not need a background upgrade.
    pub snapshot_high_res: bool,
}
