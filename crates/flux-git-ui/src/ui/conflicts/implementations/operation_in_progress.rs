//! The operation in progress: its sides, the files from the dialog, continuing,
//! aborting or skipping a commit.

use std::path::Path;

use flux_git::{GitError, Operation, Outcome, RepoState};
use gpui::{App, Entity, Task, Window};

use crate::model::conflicts::{describe, remaining_after};
use crate::model::log::commit_actions::is_empty_commit;
use crate::ui::conflicts::{nothing_to_apply, rebase_paused};
use crate::{self as git, GitEvent, GitStore};
use flux_base::dialog::Dialog;
use flux_base::i18n::{tr, trf};
use flux_base::notifications::Notification;

// --- The operation in progress ---

/// The repository a simple action (Continue, Abort, Skip) acts on: the active file's, if it is in
/// the middle of an operation, otherwise the first one that is; none — a message.
pub fn repo_in_progress(
    git: &Entity<GitStore>,
    active: Option<&Path>,
    cx: &mut App,
) -> Option<usize> {
    let repo = {
        let git = git.read(cx);
        let in_progress = git.repos_in_progress();
        active
            .and_then(|path| git.repo_index(path))
            .filter(|repo| in_progress.contains(repo))
            .or(in_progress.first().copied())
    };
    if repo.is_none() {
        git.update(cx, |git, cx| {
            git.report(GitEvent::Message(tr("No operation in progress").into()), cx)
        });
    }
    repo
}

/// Continue: a merge is concluded by a commit (the commit window, its message prepared by git);
/// conflicts left — the dialog; otherwise `rebase --continue` and the like.
pub fn continue_operation(
    git: Entity<GitStore>,
    repo: usize,
    on_merge_commit: impl FnOnce(&mut Window, &mut App),
    window: &mut Window,
    cx: &mut App,
) {
    let operation = git.read(cx).operation(repo);
    if operation.state == RepoState::Merging {
        on_merge_commit(window, cx);
        return git.update(cx, |git, cx| {
            git.report(
                GitEvent::Message(tr("Commit to finish the merge").into()),
                cx,
            )
        });
    }
    if remaining_after(&git, repo, &[], cx) > 0 {
        return git.update(cx, |git, cx| {
            git.report(GitEvent::ShowConflicts, cx);
            git.report(
                GitEvent::Message(tr("Resolve the conflicts first").into()),
                cx,
            );
        });
    }
    if matches!(operation.state, RepoState::Normal | RepoState::Bisecting) {
        return git.update(cx, |git, cx| {
            git.report(GitEvent::Message(tr("No operation in progress").into()), cx)
        });
    }
    let task = git.update(cx, |git, cx| git.continue_operation(repo, cx));
    go_on(git, repo, task, window, cx);
}

/// The commit nothing is left of goes, and the rebase goes on without it.
pub fn drop_emptied(git: Entity<GitStore>, repo: usize, window: &mut Window, cx: &mut App) {
    let task = git.update(cx, |git, cx| git.drop_emptied(repo, cx));
    go_on(git, repo, task, window, cx);
}

/// Tells how far the operation went.
fn go_on(
    git: Entity<GitStore>,
    repo: usize,
    task: Task<Result<Outcome, GitError>>,
    window: &mut Window,
    cx: &mut App,
) {
    let operation = git.read(cx).operation(repo);
    let (onto, _) = git.read(cx).conflict_sides(repo);
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            cx.update(|_, cx| match result {
                Ok(Outcome::Conflicts) => {
                    git.update(cx, |git, cx| git.report(GitEvent::ShowConflicts, cx));
                    stopped_on_conflicts(&git, repo, operation.state, cx);
                }
                Ok(Outcome::Paused(pause)) => rebase_paused(&git, repo, pause, cx),
                Ok(_) => finished(&git, &operation, &onto, cx),
                Err(err) => could_not_continue(&git, repo, operation.state, &err, cx),
            })
            .ok();
        })
        .detach();
}

fn could_not_continue(
    git: &Entity<GitStore>,
    repo: usize,
    state: RepoState,
    err: &GitError,
    cx: &mut App,
) {
    let applying = matches!(state, RepoState::CherryPicking | RepoState::Reverting);
    if applying && is_empty_commit(err) {
        let notification = nothing_to_apply(repo, state, true);
        return git.update(cx, |git, cx| git.notify(notification, cx));
    }
    let title = tr("Couldn't continue");
    let mut notification = Notification::error(title).body(err.to_string());
    if state == RepoState::Rebasing {
        notification = notification.action(tr("Skip Commit"), git::SkipRepoCommit { repo });
    }
    if let Some(details) = err.details() {
        let output = git::ShowGitOutput {
            title: title.to_string(),
            output: details.to_string(),
        };
        notification = notification.action(tr("Details"), output);
    }
    git.update(cx, |git, cx| git.notify(notification, cx));
}

/// The operation went on and stopped on conflicts again.
fn stopped_on_conflicts(git: &Entity<GitStore>, repo: usize, state: RepoState, cx: &mut App) {
    let title = match state {
        RepoState::Rebasing => tr("The rebase stopped on conflicts"),
        RepoState::CherryPicking => tr("The cherry-pick stopped on conflicts"),
        RepoState::Reverting => tr("The revert stopped on conflicts"),
        _ => tr("Conflicts"),
    };
    let notification = Notification::warning(title)
        .body(describe(git.read(cx), repo))
        .action(tr("Resolve…"), git::ResolveConflicts)
        .action(tr("Abort"), git::AbortRepoOperation { repo });
    git.update(cx, |git, cx| git.notify(notification, cx));
}

/// Continue or Skip went through to the end.
fn finished(git: &Entity<GitStore>, operation: &Operation, onto: &str, cx: &mut App) {
    let notification = match operation.state {
        RepoState::Rebasing => {
            let notification = Notification::success(tr("Rebase finished"));
            match &operation.rebase_branch {
                Some(branch) => notification.body(trf("{0} is on top of {1}", &[branch, &onto])),
                None => notification,
            }
        }
        RepoState::CherryPicking => Notification::success(tr("Cherry-pick finished")),
        RepoState::Reverting => Notification::success(tr("Revert finished")),
        _ => Notification::success(tr("Done")),
    };
    git.update(cx, |git, cx| git.notify(notification, cx));
}

/// Abort, after a question: the branch and the working tree go back to where they were.
pub fn abort_operation(git: Entity<GitStore>, repo: usize, window: &mut Window, cx: &mut App) {
    let state = git.read(cx).operation(repo).state;
    let (question, detail, done) = match state {
        RepoState::Merging => (
            tr("Abort the merge?"),
            tr(
                "The branch and the working tree go back to where they were before the merge; local changes stashed for it come back.",
            ),
            tr("Merge aborted"),
        ),
        RepoState::Rebasing => (
            tr("Abort the rebase?"),
            tr(
                "The branch goes back to where it was before the rebase; local changes stashed for it come back.",
            ),
            tr("Rebase aborted"),
        ),
        RepoState::CherryPicking => (
            tr("Abort the cherry-pick?"),
            tr("The branch and the working tree go back to where they were before it."),
            tr("Cherry-pick aborted"),
        ),
        RepoState::Reverting => (
            tr("Abort the revert?"),
            tr("The branch and the working tree go back to where they were before it."),
            tr("Revert aborted"),
        ),
        RepoState::Normal | RepoState::Bisecting => {
            return git.update(cx, |git, cx| {
                git.report(GitEvent::Message(tr("No operation in progress").into()), cx)
            });
        }
    };
    let answer = Dialog::warning(question)
        .message(detail)
        .danger(tr("Abort"))
        .cancel(tr("Cancel"))
        .show(window, cx);
    window
        .spawn(cx, async move |cx| {
            if answer.await != Some(0) {
                return;
            }
            let Ok(task) = git.update(cx, |git, cx| git.abort_operation(repo, cx)) else {
                return;
            };
            let result = task.await;
            git.update(cx, |git, cx| match result {
                Ok(()) => git.notify(Notification::info(done), cx),
                Err(err) => git.notify_error(tr("Couldn't abort"), &err, cx),
            })
            .ok();
        })
        .detach();
}

/// Skip Commit (a rebase), after a question: the commit that stopped is left out.
pub fn skip_commit(git: Entity<GitStore>, repo: usize, window: &mut Window, cx: &mut App) {
    let operation = git.read(cx).operation(repo);
    if operation.state != RepoState::Rebasing {
        return git.update(cx, |git, cx| {
            git.report(
                GitEvent::Message(tr("Only a rebase can skip a commit").into()),
                cx,
            )
        });
    }
    let commit = operation
        .stopped_at
        .as_deref()
        .map(|oid| oid.chars().take(7).collect::<String>())
        .unwrap_or_default();
    let answer = Dialog::warning(trf("Skip the commit {0}?", &[&commit]))
        .message(tr("Its changes are left out of the rebased branch."))
        .danger(tr("Skip"))
        .cancel(tr("Cancel"))
        .show(window, cx);
    let (onto, _) = git.read(cx).conflict_sides(repo);
    window
        .spawn(cx, async move |cx| {
            if answer.await != Some(0) {
                return;
            }
            let Ok(task) = git.update(cx, |git, cx| git.skip_commit(repo, cx)) else {
                return;
            };
            let result = task.await;
            cx.update(|_, cx| match result {
                Ok(Outcome::Conflicts) => {
                    git.update(cx, |git, cx| git.report(GitEvent::ShowConflicts, cx));
                    stopped_on_conflicts(&git, repo, RepoState::Rebasing, cx);
                }
                Ok(Outcome::Paused(pause)) => rebase_paused(&git, repo, pause, cx),
                Ok(_) => finished(&git, &operation, &onto, cx),
                Err(err) => git.update(cx, |git, cx| {
                    git.notify_error(tr("Couldn't skip the commit"), &err, cx)
                }),
            })
            .ok();
        })
        .detach();
}
