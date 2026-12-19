use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use flux_git::FileStatus;

use crate::git::model::store::Change;

/// Lookups over the statuses of all repositories, rebuilt when a status changes: the tree, the
/// tabs, the launchpad and the commit window ask every frame.
#[derive(Default)]
pub(in crate::git::model::store) struct StatusIndex {
    /// Changed files of every repository, by repository and path.
    pub(in crate::git::model::store) changes: Vec<Change>,
    pub(in crate::git::model::store) statuses: HashMap<PathBuf, FileStatus>,
    /// Directories with a tracked change inside, up to the project root (or the repository's top,
    /// for a repository outside the root).
    pub(in crate::git::model::store) changed_dirs: HashSet<PathBuf>,
    pub(in crate::git::model::store) untracked_dirs: HashSet<PathBuf>,
}
