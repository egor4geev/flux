use crate::cli::GitError;
use crate::repo::Repo;
use crate::services::ops::{Outcome, rebase_outcome, step_outcome};
use crate::status::RepoState;

/// Continues the operation after the conflicts are resolved: `rebase --continue`, `cherry-pick
/// --continue`, `revert --continue` (the commit messages stay as they are: no editor opens). A merge
/// is concluded by a commit instead (the commit window). `Conflicts` — the next step stopped too
/// (or conflicts are still there); `Paused` — a rebase came to a step that waits for the user.
pub fn continue_operation(repo: &Repo, state: RepoState) -> Result<Outcome, GitError> {
    let command = match state {
        RepoState::Rebasing => "rebase",
        RepoState::CherryPicking => "cherry-pick",
        RepoState::Reverting => "revert",
        RepoState::Merging => {
            return Err(GitError::Failed {
                command: "git merge --continue".into(),
                message: "Commit the changes to conclude the merge".into(),
            });
        }
        RepoState::Normal | RepoState::Bisecting => return Err(nothing_in_progress("continue")),
    };
    let result = repo
        .git()
        .no_editor()
        .args([command, "--continue"])
        .output()
        .map(drop);
    match state {
        RepoState::Rebasing => rebase_outcome(repo, result),
        _ => step_outcome(repo, result),
    }
}

/// Aborts the operation: the branch and the working tree go back to where they were before it
/// (`merge --abort`, `rebase --abort`, …); an autostash comes back.
pub fn abort_operation(repo: &Repo, state: RepoState) -> Result<(), GitError> {
    let command = match state {
        RepoState::Merging => "merge",
        RepoState::Rebasing => "rebase",
        RepoState::CherryPicking => "cherry-pick",
        RepoState::Reverting => "revert",
        RepoState::Normal | RepoState::Bisecting => return Err(nothing_in_progress("abort")),
    };
    let result = repo.git().args([command, "--abort"]).output().map(drop);
    crate::rebase::clean_up_finished(repo);
    result
}

/// Rebase: skips the commit that stopped (`rebase --skip`).
pub fn skip_commit(repo: &Repo) -> Result<Outcome, GitError> {
    let result = repo
        .git()
        .no_editor()
        .args(["rebase", "--skip"])
        .output()
        .map(drop);
    rebase_outcome(repo, result)
}

pub(in crate::services::ops) fn nothing_in_progress(what: &str) -> GitError {
    GitError::Failed {
        command: format!("git {what}"),
        message: "No merge, rebase, cherry-pick or revert is in progress".into(),
    }
}
