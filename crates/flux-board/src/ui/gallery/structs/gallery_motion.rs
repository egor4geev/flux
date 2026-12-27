use std::collections::HashMap;
use std::time::Instant;

use gpui::{Bounds, Pixels};

use crate::ui::gallery::enums::preview_motion::PreviewMotion;

/// Geometry only for painted cards. Indices are local to the current filtered order.
#[derive(Default)]
pub(in crate::ui::gallery) struct GalleryMotion {
    pub(in crate::ui::gallery) visible: HashMap<usize, Bounds<Pixels>>,
    pub(in crate::ui::gallery) origins: HashMap<usize, Bounds<Pixels>>,
    pub(in crate::ui::gallery) zoom_since: Option<Instant>,
    pub(in crate::ui::gallery) zoom: f32,
    pub(in crate::ui::gallery) preview: Option<Bounds<Pixels>>,
    pub(in crate::ui::gallery) transition: PreviewMotion,
    pub(in crate::ui::gallery) since: Option<Instant>,
    pub(in crate::ui::gallery) progress: f32,
}
