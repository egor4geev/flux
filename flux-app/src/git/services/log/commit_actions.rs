//! The commit operations' jobs of several steps with git: cherry-pick or revert and whether local
//! changes wait in the autostash, skipping an applied commit, what Undo Commit reads. Run in the
//! store's background tasks.

use flux_git::{CommitDetails, GitError, Outcome, Repo};

use crate::git::model::log::commit_actions::{Applied, autostash_message};

/// Cherry-picks (`oids` oldest first) or reverts (newest first) commits with local changes stashed
/// around it, and tells whether they wait in the top stash after a stop on conflicts; runs in
/// `GitStore::run`'s background task.
pub(in crate::git) fn apply_commits(
    repo: &Repo,
    oids: &[String],
    revert: bool,
) -> Result<Applied, GitError> {
    let outcome = if revert {
        flux_git::revert(repo, oids, true)?
    } else {
        flux_git::cherry_pick(repo, oids, true)?
    };
    // Stopped on conflicts with local changes put aside: they wait in the top stash.
    let stashed = outcome == Outcome::Conflicts
        && flux_git::stashes(repo)?
            .first()
            .is_some_and(|stash| stash.message.contains(autostash_message(revert)));
    Ok(Applied { outcome, stashed })
}

/// `git cherry-pick --skip` / `git revert --skip`; runs in `GitStore::run`'s background task.
pub(in crate::git) fn skip_applied(repo: &Repo, revert: bool) -> Result<(), GitError> {
    let command = if revert { "revert" } else { "cherry-pick" };
    repo.git()
        .no_editor()
        .args([command, "--skip"])
        .output()
        .map(drop)
}

/// Whether a commit is pushed, and its details (for Undo Commit); runs in `GitStore::read`'s
/// background task.
pub(in crate::git) fn read_undone(
    repo: &Repo,
    oid: &str,
) -> Result<(bool, CommitDetails), GitError> {
    let pushed = flux_git::log::is_pushed(repo, oid)?;
    let details = flux_git::log::commit_details(repo, oid)?;
    Ok((pushed, details))
}
