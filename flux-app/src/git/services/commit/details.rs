//! Reading the details of the selected commits with git, in the store's background task.

use flux_git::{GitError, Repo};

use crate::git::model::commit::details::{Details, merge_files};

/// At most this many selected commits are read in detail.
pub(in crate::git) const MAX_COMMITS: usize = 50;

/// The details of commits (`oids` newest first, at most [`MAX_COMMITS`]) and their files merged;
/// runs in `GitStore::read`'s background task.
pub(in crate::git) fn read_details(repo: &Repo, oids: &[String]) -> Result<Details, GitError> {
    let commits = oids
        .iter()
        .take(MAX_COMMITS)
        .map(|oid| flux_git::log::commit_details(repo, oid))
        .collect::<Result<Vec<_>, _>>()?;
    let files = merge_files(&commits);
    Ok((commits, files))
}
