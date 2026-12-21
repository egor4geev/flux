//! The operation in progress: its sides, the files from the dialog, continuing,
//! aborting or skipping a commit.

use std::path::Path;

use flux_git::{Outcome, RepoState};
use gpui::{App, Entity, Window};

use crate::base::dialog::Dialog;
use crate::base::notifications::Notification;
use crate::git::model::conflicts::{describe, remaining_after};
use crate::git::{self, GitEvent, GitStore};
use crate::i18n::{tr, trf};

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

/// The last conflict of a repository is resolved: a notification with the step that concludes the
/// operation (Commit for a merge, Continue for a rebase…).
pub fn notify_resolved(git: &Entity<GitStore>, repo: usize, cx: &mut App) {
    let state = git.read(cx).operation(repo).state;
    let several = git.read(cx).repos().len() > 1;
    let mut notification = Notification::success(tr("All conflicts are resolved"));
    if several {
        notification = notification.body(git.read(cx).repo_name(repo));
    }
    notification = match state {
        RepoState::Merging => notification
            .body(tr("Commit to finish the merge"))
            .action(tr("Commit…"), git::Commit),
        RepoState::Rebasing => notification
            .body(tr("Continue the rebase with the next commit"))
            .action(tr("Continue Rebase"), git::ContinueRepoOperation { repo }),
        RepoState::CherryPicking | RepoState::Reverting => notification
            .body(tr("Continue to finish the operation"))
            .action(tr("Continue"), git::ContinueRepoOperation { repo }),
        RepoState::Normal | RepoState::Bisecting => notification
            .body(tr(
                "The stash is kept: drop it in the Stash tab when you no longer need it",
            ))
            .action(tr("Show Stashes"), git::UnstashChanges),
    };
    git.update(cx, |git, cx| git.notify(notification, cx));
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
    let (onto, _) = git.read(cx).conflict_sides(repo);
    let branch = operation.rebase_branch.clone();
    let state = operation.state;
    let task = git.update(cx, |git, cx| git.continue_operation(repo, cx));
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            cx.update(|_, cx| {
                // Without conflicts, a rebase still in progress stopped at the next `edit`.
                let now = git
                    .read(cx)
                    .repos()
                    .get(repo)
                    .map(|entry| flux_git::operation(&entry.repo));
                match result {
                    Ok(outcome)
                        if outcome != Outcome::Conflicts
                            && state == RepoState::Rebasing
                            && now
                                .as_ref()
                                .is_some_and(|op| op.state == RepoState::Rebasing) =>
                    {
                        let at: String = now
                            .and_then(|op| op.stopped_at)
                            .map(|oid| oid.chars().take(8).collect())
                            .unwrap_or_default();
                        let notification =
                            Notification::info(trf("Stopped at {0} for editing", &[&at]))
                                .body(tr(
                                    "Amend the commit as you need, then continue the rebase.",
                                ))
                                .action(tr("Continue Rebase"), git::ContinueRepoOperation { repo })
                                .action(tr("Abort Rebase"), git::AbortRepoOperation { repo });
                        git.update(cx, |git, cx| git.notify(notification, cx));
                    }
                    Ok(Outcome::Conflicts) => {
                        git.update(cx, |git, cx| git.report(GitEvent::ShowConflicts, cx));
                        stopped_on_conflicts(&git, repo, state, cx);
                    }
                    Ok(_) => finished(&git, repo, state, branch, onto, cx),
                    Err(err) => {
                        let mut notification =
                            Notification::error(tr("Couldn't continue")).body(err.to_string());
                        if state == RepoState::Rebasing {
                            // "Nothing to commit" after taking the upstream's side: the commit is empty.
                            notification = notification
                                .action(tr("Skip Commit"), git::SkipRepoCommit { repo });
                        }
                        if let Some(details) = err.details() {
                            notification = notification.action(
                                tr("Details"),
                                git::ShowGitOutput {
                                    title: tr("Couldn't continue").to_string(),
                                    output: details.to_string(),
                                },
                            );
                        }
                        git.update(cx, |git, cx| git.notify(notification, cx));
                    }
                }
            })
            .ok();
        })
        .detach();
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

/// Continue or Skip went through: the operation finished — or paused at a step that isn't a
/// conflict (an `edit` of an interactive rebase).
fn finished(
    git: &Entity<GitStore>,
    repo: usize,
    state: RepoState,
    branch: Option<String>,
    onto: String,
    cx: &mut App,
) {
    let still = git
        .read(cx)
        .repos()
        .get(repo)
        .map(|entry| flux_git::operation(&entry.repo).state)
        .unwrap_or_default();
    let notification = if still == state {
        Notification::info(match state {
            RepoState::Rebasing => tr("The rebase paused"),
            _ => tr("The operation paused"),
        })
        .body(describe(git.read(cx), repo))
        .action(tr("Continue"), git::ContinueRepoOperation { repo })
        .action(tr("Abort"), git::AbortRepoOperation { repo })
    } else {
        match state {
            RepoState::Rebasing => {
                let notification = Notification::success(tr("Rebase finished"));
                match branch {
                    Some(branch) => {
                        notification.body(trf("{0} is on top of {1}", &[&branch, &onto]))
                    }
                    None => notification,
                }
            }
            RepoState::CherryPicking => Notification::success(tr("Cherry-pick finished")),
            RepoState::Reverting => Notification::success(tr("Revert finished")),
            _ => Notification::success(tr("Done")),
        }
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
    let detail = format!("{}\n\n{detail}", describe(git.read(cx), repo));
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
    let branch = operation.rebase_branch.clone();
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
                Ok(_) => finished(&git, repo, RepoState::Rebasing, branch, onto, cx),
                Err(err) => git.update(cx, |git, cx| {
                    git.notify_error(tr("Couldn't skip the commit"), &err, cx)
                }),
            })
            .ok();
        })
        .detach();
}
