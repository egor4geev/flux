//! Undo Commit.

use super::cherry_pick_and_revert::reset_to;
use flux_git::ResetMode;
use gpui::{Context, Window};

use crate::base::dialog::Dialog;
use crate::base::notifications::Notification;
use crate::git;
use crate::git::services::log::commit_actions as commit_actions_services;
use crate::git::ui::log::commit_actions::{notify, notify_error};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

// --- Undo Commit ---

/// Undo Commit: HEAD goes back to its parent, the changes stay staged (`reset --soft`); a commit
/// already pushed is asked about (undoing it needs a force push later).
pub(in crate::git::ui::log::commit_actions) fn undo_commit(
    workspace: &mut Workspace,
    repo: usize,
    oid: String,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let read = workspace.git().update(cx, |git, cx| {
        let oid = oid.clone();
        git.read(repo, cx, move |repo| {
            commit_actions_services::read_undone(repo, &oid)
        })
    });
    cx.spawn_in(window, async move |this, cx| {
        let (pushed, details) = match read.await {
            Ok(read) => read,
            Err(error) => {
                this.update(cx, |this, cx| {
                    notify_error(this, repo, tr("Undo Commit failed"), &error, cx)
                })
                .ok();
                return;
            }
        };
        if pushed {
            let answer = this.update_in(cx, |_, window, cx| {
                Dialog::warning(tr("The commit is already pushed"))
                    .message(tr(
                        "Undoing it rewrites history others may have: the branch will need a force push.",
                    ))
                    .danger(tr("Undo Commit"))
                    .cancel(tr("Cancel"))
                    .show(window, cx)
            });
            let Ok(answer) = answer else {
                return;
            };
            if answer.await != Some(0) {
                return;
            }
        }
        let Some(parent) = details.commit.parents.first().cloned() else {
            return;
        };
        let task = this.update(cx, |this, cx| {
            this.git()
                .update(cx, |git, cx| reset_to(git, repo, parent, ResetMode::Soft, cx))
        });
        let Ok(task) = task else {
            return;
        };
        let result = task.await;
        this.update_in(cx, |this, window, cx| match result {
            Ok(()) => {
                // As in JetBrains: the undone commit's message waits in the commit window.
                let panel = this.commit_panel(window, cx);
                panel.update(cx, |panel, cx| panel.set_message(&details.message, cx));
                let notification = Notification::success(tr("Commit undone"))
                    .body(trf(
                        "Its changes are back in the commit window: {0}",
                        &[&details.commit.summary],
                    ))
                    .action(tr("Commit…"), git::Commit);
                notify(this, repo, notification, cx)
            }
            Err(error) => notify_error(this, repo, tr("Undo Commit failed"), &error, cx),
        })
        .ok();
    })
    .detach();
}
