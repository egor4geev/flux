use std::ops::Range;

use flux_syntax::HighlightSpan;

use crate::api::NavTarget;

/// A place of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocationRow {
    pub target: NavTarget,
    /// The line of code without indentation, possibly cut ("…" at the cut edges).
    pub text: String,
    /// The symbol within `text`, in characters.
    pub symbol: Range<usize>,
    /// The syntax colors of `text`.
    pub highlights: Vec<HighlightSpan>,
    /// Counting from one.
    pub line: usize,
    pub file_name: String,
    /// The file's folder relative to the project root (`~` outside it), shortened; empty for a
    /// file in the root.
    pub folder: String,
}
