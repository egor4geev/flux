// --- Thumbs ---

/// A thumb along its track, in pixels along the track's axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::editor) struct Thumb {
    pub(in crate::editor::model::scrollbar) track_start: f32,
    pub(in crate::editor::model::scrollbar) track_len: f32,
    pub(in crate::editor) start: f32,
    pub(in crate::editor) len: f32,
    pub(in crate::editor) max_scroll: f32,
}
