//! The tab of a file's changes.

use std::path::PathBuf;

use crate::project::api::TabArea;

/// A tab with the changes of a file in the working tree. Comparisons of revisions and an agent's
/// proposals aren't saved: they belong to a moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedDiff {
    pub path: PathBuf,
    /// Its place among the saved tabs of all kinds.
    pub index: usize,
    /// It had the keyboard.
    pub active: bool,
    pub area: TabArea,
    /// It was the tab in sight in its area.
    pub shown: bool,
    /// It is pinned: first in its strip.
    pub pinned: bool,
}
