//! Helpers of the flows: the current repository, titles, notifications.

use flux_git::GitError;
use gpui::{App, Context};

use crate::base::notifications::Notification;
use crate::git::GitStore;
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

/// How many files a question lists before "and N more".
const LISTED_FILES: usize = 8;

// --- Helpers ---

/// The repository the window works with now; without one, a message.
pub(in crate::git::ui::branches::dialogs) fn current_repo(
    workspace: &mut Workspace,
    cx: &mut Context<Workspace>,
) -> Option<usize> {
    let active = workspace.active_path(cx);
    let repo = workspace.git().read(cx).current_repo(active.as_deref());
    if repo.is_none() {
        workspace.show_message(tr("No Git repository").into(), cx);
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

pub(in crate::git::ui::branches::dialogs) fn short(oid: &str) -> String {
    oid.chars().take(7).collect()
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
    workspace: &Workspace,
    notification: Notification,
    cx: &mut App,
) {
    workspace
        .git()
        .update(cx, |git, cx| git.notify(notification, cx));
}

pub(in crate::git::ui::branches::dialogs) fn notify_error(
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

/// Paths for a question: the first few, then "and N more".
pub(in crate::git::ui::branches::dialogs) fn listed(paths: &[String]) -> String {
    let mut lines: Vec<String> = paths.iter().take(LISTED_FILES).cloned().collect();
    if paths.len() > LISTED_FILES {
        lines.push(trf("and {0} more", &[&(paths.len() - LISTED_FILES)]));
    }
    lines.join("\n")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_file_lists_are_cut() {
        let files: Vec<String> = (0..10).map(|n| format!("f{n}.rs")).collect();
        let text = listed(&files);
        assert_eq!(text.lines().count(), LISTED_FILES + 1);
        assert!(text.ends_with("and 2 more"));
    }
}
