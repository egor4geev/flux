use crate::services::status::{ConflictKind, FileStatus};

/// A changed file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusEntry {
    /// Relative to the working tree, with `/`.
    pub path: String,
    /// The path before a rename or copy.
    pub orig_path: Option<String>,
    pub status: FileStatus,
    /// The index differs from HEAD.
    pub staged: bool,
    /// The working tree differs from the index.
    pub unstaged: bool,
    /// How a conflicted file conflicts ([`FileStatus::Conflicted`] only).
    pub conflict: Option<ConflictKind>,
}
