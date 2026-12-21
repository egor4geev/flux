use std::path::PathBuf;

use crate::list::EntryKind;

/// A visible tree row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub path: PathBuf,
    pub name: String,
    /// Nesting depth: children of the root are 0.
    pub depth: usize,
    pub kind: EntryKind,
    pub ignored: bool,
    /// The directory is expanded; `false` for files.
    pub expanded: bool,
}
