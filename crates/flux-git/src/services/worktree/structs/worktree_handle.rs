use std::path::PathBuf;

/// Handle to a created linked worktree returned by [`create_worktree`](crate::create_worktree) /
/// [`create_unique_worktree`](crate::create_unique_worktree).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeHandle {
    pub path: PathBuf,
    pub branch: String,
    pub repo_root: PathBuf,
    pub created_branch: bool,
}
