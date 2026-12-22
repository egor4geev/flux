//! The columns a theme scope covers on one line.

use crate::api::Highlight;

/// A highlighted span of a line: the character columns `start..end` (end exclusive) within the
/// line, excluding its line break.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighlightSpan {
    pub start: usize,
    pub end: usize,
    pub highlight: Highlight,
}
