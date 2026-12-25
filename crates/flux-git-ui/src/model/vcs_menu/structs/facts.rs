use flux_git::{FileStatus, RepoState};

/// What the menu is decided by.
#[derive(Debug, Clone, Default)]
pub(crate) struct Facts {
    pub(crate) has_repo: bool,
    /// Some repository is on a branch (not on a detached HEAD).
    pub(crate) on_branch: bool,
    pub(crate) has_changes: bool,
    pub(crate) has_conflicts: bool,
    /// The repositories with an operation in progress.
    pub(crate) operations: Vec<RepoState>,
    /// The active file is inside a repository, and what git says of it.
    pub(crate) file_in_repo: bool,
    pub(crate) file_status: Option<FileStatus>,
    pub(crate) has_selection: bool,
}
