//! Reading the plan and running the rewrite, and its report.

use flux_git::{GitError, Outcome, RepoState};
use gpui::{App, Entity, Window};

use crate::base::dialog::Dialog;
use crate::base::notifications::Notification;
use crate::git::model::rebase::{Ended, Rewrite, short};
use crate::git::services::rebase::ended;
use crate::git::{self, GitEvent, GitStore};
use crate::i18n::{tr, trf, trn};

// --- Reading and running ---

/// Refuses while the repository is in the middle of an operation.
pub(in crate::git::ui::rebase) fn busy(git: &Entity<GitStore>, repo: usize, cx: &mut App) -> bool {
    let state = git.read(cx).operation(repo).state;
    if matches!(state, RepoState::Normal | RepoState::Bisecting) {
        return false;
    }
    git.update(cx, |git, cx| {
        git.report(
            GitEvent::Message(tr("Finish the operation in progress first").into()),
            cx,
        )
    });
    true
}

pub(in crate::git::ui::rebase) fn notify(
    git: &Entity<GitStore>,
    notification: Notification,
    cx: &mut App,
) {
    git.update(cx, |git, cx| git.notify(notification, cx));
}

pub(in crate::git::ui::rebase) fn notify_error(
    git: &Entity<GitStore>,
    title: &str,
    error: &GitError,
    cx: &mut App,
) {
    git.update(cx, |git, cx| git.notify_error(title, error, cx));
}

/// Asks first if `oldest` (the oldest commit rewritten) is on a remote; then runs `job`.
pub(in crate::git::ui::rebase) fn rewrite(
    git: Entity<GitStore>,
    repo: usize,
    oldest: String,
    kind: Rewrite,
    job: impl FnOnce(&flux_git::Repo) -> Result<Outcome, GitError> + Send + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let pushed = git.update(cx, |git, cx| {
        git.read(repo, cx, move |repo| {
            flux_git::log::is_pushed(repo, &oldest)
        })
    });
    window
        .spawn(cx, async move |cx| {
            // Can't tell — go on: the push will say if it is rejected.
            let pushed = pushed.await.unwrap_or(false);
            if pushed {
                let Ok(answer) = cx.update(|window, cx| {
                    Dialog::warning(tr("These commits are already pushed"))
                        .message(tr(
                            "Rewriting them changes the history others may have. The branch will need a force push.",
                        ))
                        .danger(tr("Rewrite Anyway"))
                        .cancel(tr("Cancel"))
                        .show(window, cx)
                }) else {
                    return;
                };
                if answer.await != Some(0) {
                    return;
                }
            }
            let Ok(task) = git.update(cx, |git, cx| {
                git.run(repo, tr("Rebasing…"), cx, move |repo| {
                    job(repo).map(|outcome| ended(repo, outcome))
                })
            }) else {
                return;
            };
            let result = task.await;
            cx.update(|_, cx| report(&git, repo, kind, result, cx)).ok();
        })
        .detach();
}

/// Tells how a rewrite went: done, stopped on conflicts, or stopped at an `edit`.
fn report(
    git: &Entity<GitStore>,
    repo: usize,
    kind: Rewrite,
    result: Result<Ended, GitError>,
    cx: &mut App,
) {
    let ended = match result {
        Ok(ended) => ended,
        Err(error) => {
            let title = match kind {
                Rewrite::Reword => tr("Couldn't edit the commit message"),
                _ => tr("Rebase failed"),
            };
            return notify_error(git, title, &error, cx);
        }
    };
    if ended.outcome == Outcome::Conflicts {
        let rebasing = ended.operation.state == RepoState::Rebasing;
        if ended.conflicts {
            git.update(cx, |git, cx| git.report(GitEvent::ShowConflicts, cx));
            let mut notification = Notification::warning(if rebasing {
                tr("Rebase stopped on conflicts")
            } else {
                tr("Local changes came back with conflicts")
            });
            notification = notification.body(if rebasing {
                tr("Resolve the conflicts, then continue the rebase.")
            } else {
                tr("Resolve the conflicts of the changes stashed around the rebase.")
            });
            notification = notification.action(tr("Resolve…"), git::ResolveConflicts);
            if rebasing {
                notification =
                    notification.action(tr("Abort Rebase"), git::AbortRepoOperation { repo });
            }
            return notify(git, notification, cx);
        }
        if rebasing {
            // Stopped at an `edit`.
            let at = ended
                .operation
                .stopped_at
                .as_deref()
                .map(short)
                .unwrap_or_default()
                .to_string();
            let notification = Notification::info(trf("Stopped at {0} for editing", &[&at]))
                .body(tr(
                    "Amend the commit as you need, then continue the rebase.",
                ))
                .action(tr("Continue Rebase"), git::ContinueRepoOperation { repo })
                .action(tr("Abort Rebase"), git::AbortRepoOperation { repo });
            return notify(git, notification, cx);
        }
    }
    let title = match kind {
        Rewrite::Interactive { count } => trn(count, "Rebased {n} commit", "Rebased {n} commits"),
        Rewrite::Reword => tr("Commit message updated").to_string(),
        Rewrite::Meld {
            squash: true,
            count,
        } => trn(count, "Squashed {n} commit", "Squashed {n} commits"),
        Rewrite::Meld {
            squash: false,
            count,
        } => trn(count, "Fixed up {n} commit", "Fixed up {n} commits"),
        Rewrite::Drop { count } => trn(count, "Dropped {n} commit", "Dropped {n} commits"),
    };
    notify(git, Notification::success(title), cx);
}
