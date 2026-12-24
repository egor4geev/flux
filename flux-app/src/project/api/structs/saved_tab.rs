//! Where to resume reading a document.

use std::path::PathBuf;

use crate::project::api::TabArea;

/// A document's tab.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedTab {
    pub path: PathBuf,
    /// The caret: a zero-based line and a column in characters.
    pub line: usize,
    pub column: usize,
    /// The first visible line (fractional: a line scrolled partly off the top).
    pub scroll: f32,
    /// The area of tabs it stands in.
    pub area: TabArea,
    /// It is the tab in sight in its area.
    pub shown: bool,
    /// It is pinned: first in its strip.
    pub pinned: bool,
}
