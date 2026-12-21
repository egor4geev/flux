//! Undo Commit.

use super::cherry_pick_and_revert::reset_to;
use flux_git::ResetMode;
use gpui::{App, Entity, Window};

use crate::base::dialog::Dialog;
use crate::base::notifications::Notification;
use crate::git::services::log::commit_actions as commit_actions_services;
use crate::git::ui::log::commit_actions::{notify, notify_error};
use crate::git::{self, GitStore};
use crate::i18n::{tr, trf};

// --- Undo Commit ---

/// Undo Commit: HEAD goes back to its parent, the changes stay staged (`reset --soft`); a commit
/// already pushed is asked about (undoing it needs a force push later).
pub fn undo_commit(
    git: Entity<GitStore>,
    repo: usize,
    oid: String,
    set_commit_message: impl FnOnce(String, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let read = git.update(cx, |git, cx| {
        let oid = oid.clone();
        git.read(repo, cx, move |repo| {
            commit_actions_services::read_undone(repo, &oid)
        })
    });
    window
        .spawn(cx, async move |cx| {
            let (pushed, details) = match read.await {
                Ok(read) => read,
                Err(error) => {
                    cx.update(|_, cx| {
                        notify_error(&git, repo, tr("Undo Commit failed"), &error, cx)
                    })
                    .ok();
                    return;
                }
            };
            if pushed {
                let Ok(answer) = cx.update(|window, cx| {
                    Dialog::warning(tr("The commit is already pushed"))
                        .message(tr(
                            "Undoing it rewrites history others may have: the branch will need a force push.",
                        ))
                        .danger(tr("Undo Commit"))
                        .cancel(tr("Cancel"))
                        .show(window, cx)
                }) else {
                    return;
                };
                if answer.await != Some(0) {
                    return;
                }
            }
            let Some(parent) = details.commit.parents.first().cloned() else {
                return;
            };
            let Ok(task) =
                git.update(cx, |git, cx| reset_to(git, repo, parent, ResetMode::Soft, cx))
            else {
                return;
            };
            let result = task.await;
            cx.update(|window, cx| match result {
                Ok(()) => {
                    // As in JetBrains: the undone commit's message waits in the commit window.
                    set_commit_message(details.message, window, cx);
                    let notification = Notification::success(tr("Commit undone"))
                        .body(trf(
                            "Its changes are back in the commit window: {0}",
                            &[&details.commit.summary],
                        ))
                        .action(tr("Commit…"), git::Commit);
                    notify(&git, repo, notification, cx)
                }
                Err(error) => notify_error(&git, repo, tr("Undo Commit failed"), &error, cx),
            })
            .ok();
        })
        .detach();
}
