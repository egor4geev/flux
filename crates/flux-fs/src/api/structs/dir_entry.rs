//! One entry returned by a directory read.

use crate::EntryKind;

/// A directory entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    /// The name within the directory (not a path).
    pub name: String,
    pub kind: EntryKind,
    /// Excluded by `.gitignore` / `.ignore` (or located in an excluded directory): dimmed in the
    /// tree, absent from file search and project search.
    pub ignored: bool,
}
