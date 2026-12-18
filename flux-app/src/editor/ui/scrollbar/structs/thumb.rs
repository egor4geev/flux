// --- Thumbs ---

/// A thumb along its track, in pixels along the track's axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::editor::ui::scrollbar) struct Thumb {
    pub(in crate::editor::ui::scrollbar) track_start: f32,
    pub(in crate::editor::ui::scrollbar) track_len: f32,
    pub(in crate::editor::ui::scrollbar) start: f32,
    pub(in crate::editor::ui::scrollbar) len: f32,
    pub(in crate::editor::ui::scrollbar) max_scroll: f32,
}
