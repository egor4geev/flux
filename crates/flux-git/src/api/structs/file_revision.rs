use crate::{FileStatus, LogCommit};

/// A commit in the history of a file: where the file was then (it may have been renamed since) and
/// how the commit changed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRevision {
    pub commit: LogCommit,
    /// The file's path in this commit, relative, `/`.
    pub path: String,
    /// The path before this commit renamed it.
    pub orig_path: Option<String>,
    pub status: FileStatus,
}
