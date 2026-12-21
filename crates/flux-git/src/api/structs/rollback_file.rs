use crate::FileStatus;

/// A file to roll back: its path (relative, `/`), its status and, for a rename, the old path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackFile {
    pub path: String,
    pub status: FileStatus,
    pub orig_path: Option<String>,
}
