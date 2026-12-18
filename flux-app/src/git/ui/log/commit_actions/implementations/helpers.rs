//! Helpers of the flows: titles, notifications, the autostash's message.

use flux_git::GitError;
use gpui::App;

use crate::base::notifications::Notification;
use crate::git::GitStore;
use crate::workspace::Workspace;

// --- Helpers ---

pub(in crate::git::ui::log::commit_actions) fn short(oid: &str) -> String {
    oid.chars().take(8).collect()
}

/// A notification title that names the repository when the window has several.
fn titled(git: &GitStore, repo: usize, title: String) -> String {
    if git.repos().len() > 1 {
        format!("{title} · {}", git.repo_name(repo))
    } else {
        title
    }
}

pub(in crate::git::ui::log::commit_actions) fn notify(
    workspace: &Workspace,
    repo: usize,
    notification: Notification,
    cx: &mut App,
) {
    workspace.git().update(cx, |git, cx| {
        let title = titled(git, repo, notification.title.to_string());
        git.notify(
            Notification {
                title: title.into(),
                ..notification
            },
            cx,
        )
    });
}

pub(in crate::git::ui::log::commit_actions) fn notify_error(
    workspace: &Workspace,
    repo: usize,
    title: &str,
    error: &GitError,
    cx: &mut App,
) {
    workspace.git().update(cx, |git, cx| {
        let title = titled(git, repo, title.to_string());
        git.notify_error(&title, error, cx)
    });
}

/// The stash message a cherry-pick or revert leaves when it stopped with local changes put aside
/// (`flux_git::history`).
pub(in crate::git::ui::log::commit_actions) fn autostash_message(revert: bool) -> &'static str {
    if revert {
        "Flux: uncommitted changes before revert"
    } else {
        "Flux: uncommitted changes before cherry-pick"
    }
}
