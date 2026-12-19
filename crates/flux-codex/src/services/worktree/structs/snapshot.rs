use std::path::PathBuf;

/// The project's files as they were before an approved command ran.
#[derive(Debug)]
pub struct Snapshot {
    /// The repository's working tree root.
    pub(in crate::services::worktree) root: PathBuf,
    /// Scratch index and object folder, deleted on drop.
    pub(in crate::services::worktree) scratch: PathBuf,
    pub(in crate::services::worktree) objects: PathBuf,
    pub(in crate::services::worktree) tree: String,
}
