//! Cherry-picking and reverting commits, and skipping a commit that is already in.

use flux_git::{GitError, Outcome, RepoState, ResetMode};
use gpui::prelude::*;
use gpui::{Context, Div, Task, Window};

use crate::base::notifications::Notification;
use crate::git::actions::SkipApplied;
use crate::git::ui::log::commit_actions::{Applied, autostash_message, notify, notify_error};
use crate::git::{self, GitStore};
use crate::i18n::{tr, trn};
use crate::workspace::Workspace;

impl GitStore {
    /// Cherry-picks (oldest first) or reverts (newest first) commits; local changes in the way are
    /// stashed around it.
    fn apply_commits(
        &mut self,
        repo: usize,
        oids: Vec<String>,
        revert: bool,
        cx: &mut Context<Self>,
    ) -> Task<Result<Applied, GitError>> {
        let activity = if revert {
            tr("Reverting…")
        } else {
            tr("Cherry-picking…")
        };
        self.run(repo, activity, cx, move |repo| {
            let outcome = if revert {
                flux_git::revert(repo, &oids, true)?
            } else {
                flux_git::cherry_pick(repo, &oids, true)?
            };
            // Stopped on conflicts with local changes put aside: they wait in the top stash.
            let stashed = outcome == Outcome::Conflicts
                && flux_git::stashes(repo)?
                    .first()
                    .is_some_and(|stash| stash.message.contains(autostash_message(revert)));
            Ok(Applied { outcome, stashed })
        })
    }

    /// `git cherry-pick --skip` / `git revert --skip`: past a commit whose changes are already
    /// there.
    fn skip_applied(
        &mut self,
        repo: usize,
        revert: bool,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), GitError>> {
        self.run(repo, tr("Skipping…"), cx, move |repo| {
            let command = if revert { "revert" } else { "cherry-pick" };
            repo.git()
                .no_editor()
                .args([command, "--skip"])
                .output()
                .map(drop)
        })
    }

    pub(in crate::git::ui::log::commit_actions) fn reset_to(
        &mut self,
        repo: usize,
        oid: String,
        mode: ResetMode,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), GitError>> {
        self.run(repo, tr("Resetting…"), cx, move |repo| {
            flux_git::reset(repo, &oid, mode)
        })
    }

    pub(in crate::git::ui::log::commit_actions) fn create_tag(
        &mut self,
        repo: usize,
        name: String,
        oid: String,
        force: bool,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), GitError>> {
        self.run(repo, tr("Creating the tag…"), cx, move |repo| {
            flux_git::create_tag(repo, &name, &oid, None, force)
        })
    }
}

// --- Cherry-pick and revert ---

/// Cherry-picks (`revert == false`) or reverts the selected commits (`oids` newest first).
pub(in crate::git::ui::log::commit_actions) fn apply(
    workspace: &mut Workspace,
    repo: usize,
    oids: Vec<String>,
    revert: bool,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if oids.is_empty() {
        return;
    }
    // Cherry-pick goes oldest first; revert undoes the newest first.
    let ordered: Vec<String> = if revert {
        oids.clone()
    } else {
        oids.iter().rev().cloned().collect()
    };
    let count = oids.len();
    let task = workspace
        .git()
        .update(cx, |git, cx| git.apply_commits(repo, ordered, revert, cx));
    cx.spawn_in(window, async move |this, cx| {
        let result = task.await;
        this.update_in(cx, |this, window, cx| {
            report_applied(this, repo, count, revert, result, window, cx)
        })
        .ok();
    })
    .detach();
}

fn report_applied(
    workspace: &mut Workspace,
    repo: usize,
    count: usize,
    revert: bool,
    result: Result<Applied, GitError>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let (abort, failed) = if revert {
        (tr("Abort Revert"), tr("Revert failed"))
    } else {
        (tr("Abort Cherry-Pick"), tr("Cherry-pick failed"))
    };
    let applied = match result {
        Ok(applied) => applied,
        Err(error) => {
            // A commit whose changes are already on the branch: git stops with nothing to commit.
            let in_progress = workspace.git().read(cx).operation(repo).state;
            let stopped = matches!(in_progress, RepoState::CherryPicking | RepoState::Reverting);
            if stopped && is_empty_commit(&error) {
                let title = if revert {
                    tr("Nothing to revert: the changes are not on the branch")
                } else {
                    tr("Nothing to cherry-pick: the changes are already on the branch")
                };
                let notification = Notification::warning(title)
                    .body(tr("Skip this commit, or abort the operation."))
                    .action(tr("Skip"), SkipApplied { repo, revert })
                    .action(abort, git::AbortRepoOperation { repo });
                return notify(workspace, repo, notification, cx);
            }
            if let Some(blocked) = flux_git::blocked_by(&error)
                && !blocked.untracked.is_empty()
            {
                let notification =
                    Notification::warning(tr("Untracked files would be overwritten"))
                        .body(blocked.untracked.join("\n"));
                return notify(workspace, repo, notification, cx);
            }
            return notify_error(workspace, repo, failed, &error, cx);
        }
    };
    if applied.outcome == Outcome::Conflicts {
        crate::git::conflicts_dialog::show_conflicts(workspace, window, cx);
        let title = if revert {
            tr("Revert stopped on conflicts")
        } else {
            tr("Cherry-pick stopped on conflicts")
        };
        let mut body = tr("Resolve the conflicts, then continue.").to_string();
        if applied.stashed {
            body.push(' ');
            body.push_str(tr(
                "Your local changes are in the stash: unstash them once the operation is done.",
            ));
        }
        let notification = Notification::warning(title)
            .body(body)
            .action(tr("Resolve…"), git::ResolveConflicts)
            .action(abort, git::AbortRepoOperation { repo });
        return notify(workspace, repo, notification, cx);
    }
    let title = if revert {
        trn(count, "Reverted {n} commit", "Reverted {n} commits")
    } else {
        trn(
            count,
            "Cherry-picked {n} commit",
            "Cherry-picked {n} commits",
        )
    };
    notify(workspace, repo, Notification::success(title), cx);
}

/// git's words for a cherry-pick or revert that has nothing to commit.
fn is_empty_commit(error: &GitError) -> bool {
    error.details().is_some_and(|text| {
        text.contains("is now empty")
            || text.contains("nothing to commit")
            || text.contains("allow-empty")
    })
}

pub(in crate::git::ui::log::commit_actions) fn skip_actions(
    root: Div,
    cx: &mut Context<Workspace>,
) -> Div {
    root.on_action(cx.listener(|this, action: &SkipApplied, window, cx| {
        let (repo, revert) = (action.repo, action.revert);
        let task = this
            .git()
            .update(cx, |git, cx| git.skip_applied(repo, revert, cx));
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |this, window, cx| {
                let result = result.map(|()| Applied {
                    outcome: match this.git().read(cx).operation(repo).state {
                        RepoState::Normal => Outcome::Done,
                        _ => Outcome::Conflicts,
                    },
                    stashed: false,
                });
                match result {
                    Ok(applied) if applied.outcome == Outcome::Done => {
                        notify(this, repo, Notification::success(tr("Commit skipped")), cx)
                    }
                    other => report_applied(this, repo, 1, revert, other, window, cx),
                }
            })
            .ok();
        })
        .detach();
    }))
}
