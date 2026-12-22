//! Isolated linked `git worktree` creation and cleanup (ADR-045, Part 4).
//!
//! Automation background tasks run inside temporary linked worktrees outside the user's open
//! working tree so the main editor branch and unstaged edits are never touched.

/// The structs, one per file.
mod structs {
    pub(super) mod worktree_handle;
    pub(super) mod worktree_info;
}
/// Methods by type and free functions by purpose.
mod implementations {
    pub(super) mod branch_names;
    pub(super) mod discovery;
    pub(super) mod management;
}

pub use implementations::branch_names::sanitize_branch_name;
pub use implementations::discovery::common_git_dir;
pub use implementations::discovery::list_worktrees;
pub use implementations::management::create_unique_worktree;
pub use implementations::management::create_worktree;
pub use implementations::management::prune_worktrees;
pub use implementations::management::remove_worktree;
pub use structs::worktree_handle::WorktreeHandle;
pub use structs::worktree_info::WorktreeInfo;
