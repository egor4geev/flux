use gpui::{Pixels, Point};

/// A zoom by hand under way (the wheel, a pinch): the spot of the picture (in its own pixels) it
/// keeps under the pointer, and the zoom and the scroll it left. While nothing else has moved the
/// picture and the pointer stays, the next step keeps the same spot: a picture with room beside it
/// can't follow the pointer at first, and the spot comes back under it as the picture grows.
pub(in crate::media) struct HandZoom {
    pub(in crate::media) position: Point<Pixels>,
    pub(in crate::media) spot: (f32, f32),
    pub(in crate::media) scale: f32,
    pub(in crate::media) offset: Point<Pixels>,
}
