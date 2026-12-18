use std::ops::Range;

use crate::editor::ui::scrollbar::MarkKind;

/// A mark by the document's lines.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::editor::ui::scrollbar) struct LineMark {
    pub(in crate::editor::ui::scrollbar) kind: MarkKind,
    /// The lines it covers (half-open); empty — the boundary before `lines.start` (lines deleted
    /// there).
    pub(in crate::editor::ui::scrollbar) lines: Range<usize>,
    /// Where a click puts the caret: a character position.
    pub(in crate::editor::ui::scrollbar) target: usize,
}
