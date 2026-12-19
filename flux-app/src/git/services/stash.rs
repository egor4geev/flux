//! The Stash tab's reading of git outside the window.

use flux_git::{GitError, Repo};

/// The conflicted files of a repository as git lists them (`-z`: NUL-separated), read from git
/// itself; runs in `GitStore::read`'s background task.
pub(in crate::git) fn conflicted_names(repo: &Repo) -> Result<String, GitError> {
    repo.git()
        .read_only()
        .args(["diff", "--name-only", "-z", "--diff-filter=U"])
        .output_string()
}
