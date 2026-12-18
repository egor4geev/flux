use std::path::PathBuf;

use crate::api::LineMatch;

/// Matches in a single file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileMatches {
    /// Path relative to the project root.
    pub path: PathBuf,
    /// Lines with matches, in ascending line-number order.
    pub lines: Vec<LineMatch>,
}
