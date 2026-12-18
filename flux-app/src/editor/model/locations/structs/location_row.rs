use std::ops::Range;

use crate::editor::api::NavTarget;

/// A row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocationRow {
    pub target: NavTarget,
    /// The line of code without indentation, possibly cut ("…" at the cut edges).
    pub text: String,
    /// The symbol within `text`, in characters.
    pub symbol: Range<usize>,
    /// "src/main.rs:12" — the path relative to the project root (`~` outside it) and the line.
    pub place: String,
    pub file_name: String,
}
