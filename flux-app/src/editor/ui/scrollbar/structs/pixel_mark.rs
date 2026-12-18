use std::ops::Range;

use crate::editor::ui::scrollbar::MarkKind;

/// A mark laid out on the lane (y along the track, in window pixels).
#[derive(Debug, Clone, PartialEq)]
pub(in crate::editor::ui::scrollbar) struct PixelMark {
    pub(in crate::editor::ui::scrollbar) kind: MarkKind,
    pub(in crate::editor::ui::scrollbar) top: f32,
    pub(in crate::editor::ui::scrollbar) bottom: f32,
    pub(in crate::editor::ui::scrollbar) lines: Range<usize>,
    pub(in crate::editor::ui::scrollbar) target: usize,
}
