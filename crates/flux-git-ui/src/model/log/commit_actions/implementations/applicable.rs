//! What applies to the selected commits: the current branch, HEAD, an operation in progress.

use flux_git::RepoState;

use crate::GitStore;
use crate::model::log::commit_actions::Applicable;
use crate::model::log::view::LogSelection;

/// What applies to `selection` in the repository's state now.
pub(crate) fn applicable(selection: &LogSelection, git: &GitStore) -> Applicable {
    let entry = git.repos().get(selection.repo);
    let branch = entry.map(|entry| &entry.status.branch);
    let head = branch.and_then(|branch| branch.oid.clone());
    let first = selection.commits.first();
    Applicable {
        single: selection.commits.len() == 1,
        idle: git.operation(selection.repo).state == RepoState::Normal,
        on_branch: branch.is_some_and(|branch| branch.head.is_some()),
        has_merge: selection.commits.iter().any(|c| c.parents.len() > 1),
        is_head: selection.commits.len() == 1 && first.map(|c| &c.oid) == head.as_ref(),
        in_head: selection.in_head,
        has_parent: first.is_some_and(|c| !c.parents.is_empty()),
    }
}
