//! Pull: opening the dialog, the remote branch, running it and its report.

use flux_git::{Outcome, PullMode};
use gpui::{Context, Window};

use crate::git::model::sync::{pull_notification, split_remote_branch};
use crate::git::ui::sync::{PullDialog, show_conflicts};
use crate::git::{self, GitEvent};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

// --- Pull ---

/// The Pull dialog for the repository of the active file (or the first).
pub(in crate::git::ui::sync) fn open_pull(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().clone();
    if git.read(cx).repos().is_empty() {
        let message = tr("No Git repository");
        return git.update(cx, |git, cx| {
            git.report(GitEvent::Message(message.into()), cx)
        });
    }
    let active = workspace.active_path(cx);
    let repo = git.read(cx).current_repo(active.as_deref()).unwrap_or(0);
    let this = cx.weak_entity();
    workspace.toggle_dialog(window, cx, move |window, cx| {
        PullDialog::new(this, git, repo, window, cx)
    });
}

/// Pulls in the background, then reports.
pub(in crate::git::ui::sync) fn run_pull(
    workspace: &mut Workspace,
    repo: usize,
    remote: String,
    branch: String,
    mode: PullMode,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().clone();
    let current = git
        .read(cx)
        .current_branch(repo)
        .unwrap_or_else(|| tr("HEAD").to_string());
    let task = git.update(cx, |git, cx| git.pull(repo, &remote, &branch, mode, cx));
    let source = format!("{remote}/{branch}");
    cx.spawn_in(window, async move |this, cx| {
        let result = task.await;
        let conflicts = matches!(result, Ok(Outcome::Conflicts));
        git.update(cx, |git, cx| match &result {
            Ok(outcome) => {
                if let Some(notification) = pull_notification(*outcome, &source, &current) {
                    git.notify(notification, cx);
                }
            }
            Err(err) => git.notify_error(tr("Pull failed"), err, cx),
        })
        .ok();
        if conflicts {
            show_conflicts(&this, cx);
        }
    })
    .detach();
}

/// "Pull into 'main' Using Merge / Rebase" of a remote branch in the branches popup.
pub(in crate::git::ui::sync) fn pull_ref(
    workspace: &mut Workspace,
    action: &git::PullRef,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().clone();
    let refs = git.read(cx).refs(action.repo);
    let Some((remote, branch)) = split_remote_branch(&action.name, &refs.remotes) else {
        let message = trf("{0} isn't a branch of a remote", &[&action.name]);
        return git.update(cx, |git, cx| {
            git.report(GitEvent::Message(message.into()), cx)
        });
    };
    let mode = if action.rebase {
        PullMode::Rebase
    } else {
        PullMode::Merge
    };
    run_pull(workspace, action.repo, remote, branch, mode, window, cx);
}
