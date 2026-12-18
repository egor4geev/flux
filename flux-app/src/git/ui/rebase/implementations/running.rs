//! Reading the plan and running the rewrite, and its report.

use flux_git::{GitError, Outcome, RebaseAction, RepoState};
use gpui::{App, Context, Window};

use crate::base::dialog::Dialog;
use crate::base::notifications::Notification;
use crate::git;
use crate::git::ui::rebase::{Ended, Loaded, Rewrite, Row, short};
use crate::i18n::{tr, trf, trn};
use crate::workspace::Workspace;

// --- Reading and running ---

/// Reads the plan from `oid` up to HEAD with every commit's message, author and date.
pub(in crate::git::ui::rebase) fn load_plan(
    repo: &flux_git::Repo,
    oid: &str,
) -> Result<Loaded, GitError> {
    let plan = flux_git::rebase::rebase_plan(repo, oid)?;
    let onto = flux_git::branch::resolve(repo, &format!("{oid}^"))?;
    let mut rows = Vec::with_capacity(plan.len());
    for entry in plan.into_iter().rev() {
        let details = flux_git::log::commit_details(repo, &entry.oid)?;
        rows.push(Row {
            oid: entry.oid,
            summary: entry.summary,
            action: RebaseAction::Pick,
            message: None,
            edited: false,
            full: details.message,
            author: details.commit.author,
            time: details.commit.author_time,
        });
    }
    Ok(Loaded { rows, onto })
}

pub(in crate::git::ui::rebase) fn ended(repo: &flux_git::Repo, outcome: Outcome) -> Ended {
    let conflicts = repo
        .git()
        .read_only()
        .args(["diff", "--name-only", "--diff-filter=U"])
        .output_string()
        .is_ok_and(|files| !files.trim().is_empty());
    Ended {
        outcome,
        operation: flux_git::operation(repo),
        conflicts,
    }
}

/// Refuses while the repository is in the middle of an operation.
pub(in crate::git::ui::rebase) fn busy(
    workspace: &mut Workspace,
    repo: usize,
    cx: &mut Context<Workspace>,
) -> bool {
    let state = workspace.git().read(cx).operation(repo).state;
    if matches!(state, RepoState::Normal | RepoState::Bisecting) {
        return false;
    }
    workspace.show_message(tr("Finish the operation in progress first").into(), cx);
    true
}

pub(in crate::git::ui::rebase) fn notify(
    workspace: &Workspace,
    notification: Notification,
    cx: &mut App,
) {
    workspace
        .git()
        .update(cx, |git, cx| git.notify(notification, cx));
}

pub(in crate::git::ui::rebase) fn notify_error(
    workspace: &Workspace,
    title: &str,
    error: &GitError,
    cx: &mut App,
) {
    workspace
        .git()
        .update(cx, |git, cx| git.notify_error(title, error, cx));
}

/// Asks first if `oldest` (the oldest commit rewritten) is on a remote; then runs `job`.
pub(in crate::git::ui::rebase) fn rewrite(
    workspace: &mut Workspace,
    repo: usize,
    oldest: String,
    kind: Rewrite,
    job: impl FnOnce(&flux_git::Repo) -> Result<Outcome, GitError> + Send + 'static,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().clone();
    let pushed = git.update(cx, |git, cx| {
        git.read(repo, cx, move |repo| {
            flux_git::log::is_pushed(repo, &oldest)
        })
    });
    cx.spawn_in(window, async move |this, cx| {
        // Can't tell — go on: the push will say if it is rejected.
        let pushed = pushed.await.unwrap_or(false);
        if pushed {
            let Ok(answer) = this.update_in(cx, |_, window, cx| {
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
        let Ok(task) = this.update(cx, |this, cx| {
            this.git().update(cx, |git, cx| {
                git.run(repo, tr("Rebasing…"), cx, move |repo| {
                    job(repo).map(|outcome| ended(repo, outcome))
                })
            })
        }) else {
            return;
        };
        let result = task.await;
        this.update_in(cx, |this, window, cx| report(this, repo, kind, result, window, cx))
            .ok();
    })
    .detach();
}

/// Tells how a rewrite went: done, stopped on conflicts, or stopped at an `edit`.
fn report(
    workspace: &mut Workspace,
    repo: usize,
    kind: Rewrite,
    result: Result<Ended, GitError>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let ended = match result {
        Ok(ended) => ended,
        Err(error) => {
            let title = match kind {
                Rewrite::Reword => tr("Couldn't edit the commit message"),
                _ => tr("Rebase failed"),
            };
            return notify_error(workspace, title, &error, cx);
        }
    };
    if ended.outcome == Outcome::Conflicts {
        let rebasing = ended.operation.state == RepoState::Rebasing;
        if ended.conflicts {
            crate::git::conflicts_dialog::show_conflicts(workspace, window, cx);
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
            return notify(workspace, notification, cx);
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
            return notify(workspace, notification, cx);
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
    notify(workspace, Notification::success(title), cx);
}
