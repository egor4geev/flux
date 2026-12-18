use crate::{BranchState, RepoState, StatusEntry};

/// What `git status` says about a repository.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RepoStatus {
    pub branch: BranchState,
    /// Changed files, in git's order (by path).
    pub entries: Vec<StatusEntry>,
    pub state: RepoState,
}
