//! A rebase that stopped with nothing to resolve: why, and how it goes on.

use crate::cli::GitError;
use crate::rebase;
use crate::repo::Repo;
use crate::services::ops::implementations::control::{continue_operation, nothing_in_progress};
use crate::services::ops::{Outcome, Pause, has_unmerged};
use crate::status::{RepoState, repo_state};

/// How a step of a rebase ended: done, on conflicts (an autostash may bring them back too), or
/// waiting for the user. A commit emptied halfway, with more commits to be joined into it, is no
/// reason to wait: the rebase goes on by itself.
pub(crate) fn rebase_outcome(
    repo: &Repo,
    result: Result<(), GitError>,
) -> Result<Outcome, GitError> {
    rebase::clean_up_finished(repo);
    if has_unmerged(repo) {
        return Ok(Outcome::Conflicts);
    }
    match pause(repo) {
        Some(Pause::Emptied) if rebase::melds_next(repo) => {
            let steps = rebase::steps_done(repo);
            let result = go_on(repo);
            // git takes a step each time; if it didn't, it says why.
            match repo_state(&repo.git_dir) == RepoState::Rebasing
                && rebase::steps_done(repo) == steps
            {
                true => result.map(|()| Outcome::Paused(Pause::Emptied)),
                false => rebase_outcome(repo, result),
            }
        }
        Some(pause) => Ok(Outcome::Paused(pause)),
        None => result.map(|()| Outcome::Done),
    }
}

/// Why the rebase in progress waits, with nothing to resolve; `None` — there is none, or a step of
/// it failed.
fn pause(repo: &Repo) -> Option<Pause> {
    if repo_state(&repo.git_dir) != RepoState::Rebasing {
        return None;
    }
    if rebase::at_edit(repo) {
        return Some(Pause::Edit);
    }
    (rebase::melded_last(repo) && index_is_parents(repo)).then_some(Pause::Emptied)
}

/// Whether the index has what the parent of HEAD has: joined, the commits change nothing.
fn index_is_parents(repo: &Repo) -> bool {
    repo.git()
        .read_only()
        .args(["diff", "--cached", "--quiet", "HEAD^", "--"])
        .output()
        .is_ok()
}

fn go_on(repo: &Repo) -> Result<(), GitError> {
    let command = repo.git().no_editor().args(["rebase", "--continue"]);
    command.output().map(drop)
}

/// The rebase goes on without the commit nothing is left of ([`Pause::Emptied`]). The index and the
/// files are as its parent has them already, so only HEAD moves.
pub fn drop_emptied(repo: &Repo) -> Result<Outcome, GitError> {
    if pause(repo) != Some(Pause::Emptied) {
        return Err(nothing_in_progress("reset"));
    }
    rebase::forget_message(repo)?;
    repo.git()
        .args(["reset", "--soft", "-q", "HEAD^"])
        .output()?;
    continue_operation(repo, RepoState::Rebasing)
}
