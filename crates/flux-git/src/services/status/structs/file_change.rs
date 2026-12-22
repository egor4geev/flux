use crate::services::status::FileStatus;

/// A file changed between two revisions (a commit's files, a branch comparison, a stash): its
/// path (relative, `/`), the path before a rename or copy, and how it changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub status: FileStatus,
    pub path: String,
    pub orig_path: Option<String>,
}
