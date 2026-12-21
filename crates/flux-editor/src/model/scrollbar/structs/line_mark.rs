use std::ops::Range;

use crate::model::scrollbar::MarkKind;

/// A mark by the document's lines.
#[derive(Debug, Clone, PartialEq)]
pub struct LineMark {
    pub(crate) kind: MarkKind,
    /// The lines it covers (half-open); empty — the boundary before `lines.start` (lines deleted
    /// there).
    pub(crate) lines: Range<usize>,
    /// Where a click puts the caret: a character position.
    pub(crate) target: usize,
}
