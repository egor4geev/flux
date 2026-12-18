//! Where to resume reading a document.

use std::path::PathBuf;

/// A document's tab.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedTab {
    pub path: PathBuf,
    /// The caret: a zero-based line and a column in characters.
    pub line: usize,
    pub column: usize,
    /// The first visible line (fractional: a line scrolled partly off the top).
    pub scroll: f32,
}
