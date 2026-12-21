// --- Thumbs ---

/// A thumb along its track, in pixels along the track's axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thumb {
    pub(in crate::model::scrollbar) track_start: f32,
    pub(in crate::model::scrollbar) track_len: f32,
    pub(crate) start: f32,
    pub(crate) len: f32,
    pub(crate) max_scroll: f32,
}
