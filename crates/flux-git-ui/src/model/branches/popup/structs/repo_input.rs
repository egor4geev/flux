use std::collections::HashSet;
use std::sync::Arc;

use flux_git::Refs;

/// A repository as the popup lists it.
pub(crate) struct RepoInput {
    pub repo: usize,
    pub name: String,
    /// The current branch, or the short hash of a detached HEAD.
    pub branch: Option<String>,
    /// No commit yet: there is no branch to start another from.
    pub unborn: bool,
    pub refs: Arc<Refs>,
    pub favorites: HashSet<String>,
}
