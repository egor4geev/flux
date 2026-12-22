use crate::cli::GitError;
use crate::repo::Repo;
use crate::services::ops::{Outcome, has_unmerged, head_oid};

/// How a step of an operation ended (continue, skip, unstash): conflicts are what the index says.
pub(crate) fn step_outcome(repo: &Repo, result: Result<(), GitError>) -> Result<Outcome, GitError> {
    match result {
        _ if has_unmerged(repo) => Ok(Outcome::Conflicts),
        Ok(()) => Ok(Outcome::Done),
        Err(err) => Err(err),
    }
}

/// How a command that brings commits into the current branch ended (merge, rebase, pull), by the
/// repository rather than git's words: unmerged entries are conflicts (also those an autostash left
/// behind), an unmoved HEAD is "up to date", a HEAD that only moved forward is a fast-forward.
/// `before` — the tip that was integrated into (HEAD, or the branch a rebase checked out).
pub(crate) fn integration_outcome(
    repo: &Repo,
    before: Option<&str>,
    result: Result<(), GitError>,
) -> Result<Outcome, GitError> {
    if has_unmerged(repo) {
        return Ok(Outcome::Conflicts);
    }
    result?;
    let after = head_oid(repo);
    Ok(match (before, after.as_deref()) {
        (Some(before), Some(after)) if before == after => Outcome::UpToDate,
        (_, Some(after)) if parent_count(repo, after) > 1 => Outcome::Done,
        (None, Some(_)) => Outcome::FastForward,
        (Some(before), Some(after)) if is_ancestor(repo, before, after) => Outcome::FastForward,
        _ => Outcome::Done,
    })
}

fn is_ancestor(repo: &Repo, ancestor: &str, descendant: &str) -> bool {
    repo.git()
        .read_only()
        .args(["merge-base", "--is-ancestor", ancestor, descendant])
        .output()
        .is_ok()
}

fn parent_count(repo: &Repo, commit: &str) -> usize {
    repo.git()
        .read_only()
        .args(["rev-list", "--parents", "-n1", commit])
        .output_string()
        .map(|line| line.split_whitespace().count().saturating_sub(1))
        .unwrap_or(0)
}
