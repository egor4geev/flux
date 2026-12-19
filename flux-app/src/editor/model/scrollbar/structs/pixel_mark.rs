use std::ops::Range;

use crate::editor::model::scrollbar::MarkKind;

/// A mark laid out on the lane (y along the track, in window pixels).
#[derive(Debug, Clone, PartialEq)]
pub(in crate::editor) struct PixelMark {
    pub(in crate::editor) kind: MarkKind,
    pub(in crate::editor) top: f32,
    pub(in crate::editor) bottom: f32,
    pub(in crate::editor) lines: Range<usize>,
    pub(in crate::editor) target: usize,
}
