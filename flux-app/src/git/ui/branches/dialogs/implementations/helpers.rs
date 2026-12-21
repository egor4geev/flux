//! Helpers of the flows: the current repository, titles, notifications (a short hash and a list of
//! paths are in `model::branches::dialogs`).

use std::path::Path;

use flux_git::GitError;
use gpui::{App, Entity};

use crate::base::notifications::Notification;
use crate::git::{GitEvent, GitStore};
use crate::i18n::tr;

// --- Helpers ---

/// The repository the window works with now; without one, reports a message.
pub fn current_repo(git: &Entity<GitStore>, active: Option<&Path>, cx: &mut App) -> Option<usize> {
    let repo = git.read(cx).current_repo(active);
    if repo.is_none() {
        git.update(cx, |git, cx| {
            git.report(GitEvent::Message(tr("No Git repository").into()), cx)
        });
    }
    repo
}

/// The current branch of a repository, or the short hash of a detached HEAD.
pub(in crate::git::ui::branches::dialogs) fn current_label(git: &GitStore, repo: usize) -> String {
    git.repos()
        .get(repo)
        .and_then(|entry| entry.status.branch.label())
        .unwrap_or_else(|| "HEAD".into())
}

/// A notification title that names the repository when the window has several.
pub(in crate::git::ui::branches::dialogs) fn titled(
    git: &GitStore,
    repo: usize,
    title: String,
) -> String {
    if git.repos().len() > 1 {
        format!("{title} · {}", git.repo_name(repo))
    } else {
        title
    }
}

pub(in crate::git::ui::branches::dialogs) fn notify(
    git: &Entity<GitStore>,
    notification: Notification,
    cx: &mut App,
) {
    git.update(cx, |git, cx| git.notify(notification, cx));
}

pub(in crate::git::ui::branches::dialogs) fn notify_error(
    git: &Entity<GitStore>,
    repo: usize,
    title: &str,
    error: &GitError,
    cx: &mut App,
) {
    git.update(cx, |git, cx| {
        let title = titled(git, repo, title.to_string());
        git.notify_error(&title, error, cx)
    });
}

/// "origin/feature/x" → "feature/x" (by the repository's remotes; otherwise without the first
/// part).
pub(in crate::git::ui::branches::dialogs) fn local_name(
    git: &GitStore,
    repo: usize,
    remote_branch: &str,
) -> String {
    let refs = git.refs(repo);
    if let Some(reference) = refs.remote(remote_branch) {
        return reference.short_name().to_string();
    }
    refs.remotes
        .iter()
        .find_map(|remote| {
            remote_branch
                .strip_prefix(remote.as_str())?
                .strip_prefix('/')
                .map(str::to_string)
        })
        .unwrap_or_else(|| {
            remote_branch
                .split_once('/')
                .map_or(remote_branch, |(_, rest)| rest)
                .to_string()
        })
}
