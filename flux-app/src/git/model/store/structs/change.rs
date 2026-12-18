use std::path::PathBuf;

use flux_git::{ConflictKind, FileStatus};

/// A changed file of one of the repositories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Index in [`GitStore::repos`].
    ///
    /// [`GitStore::repos`]: crate::git::GitStore::repos
    pub repo: usize,
    pub path: PathBuf,
    /// Relative to the repository's working tree, with `/`.
    pub relative: String,
    /// The path before a rename.
    pub orig_path: Option<PathBuf>,
    pub status: FileStatus,
    /// How a conflicted file conflicts.
    pub conflict: Option<ConflictKind>,
}
