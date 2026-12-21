use gpui::{Pixels, Point};

/// A group resized by its corner handle (world sizes).
#[derive(Debug, Clone)]
pub(crate) struct ZoneResize {
    pub zone_id: String,
    pub start_window: Point<Pixels>,
    pub orig_size: (f32, f32),
    pub size: (f32, f32),
    pub moved: bool,
}
