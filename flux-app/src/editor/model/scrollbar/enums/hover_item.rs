use std::ops::Range;

use flux_git::HunkKind;

use crate::editor::diagnostics::Severity;

#[derive(Debug, Clone, PartialEq)]
pub(in crate::editor) enum HoverItem {
    Problem {
        severity: Severity,
        message: String,
        source: Option<String>,
    },
    /// Find results on the lines of the marks.
    Matches(usize),
    /// A Git change: its kind and lines (0-based, half-open).
    Change(HunkKind, Range<usize>),
}
