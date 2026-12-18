//! Pull: opening the dialog, the remote branch, running it and its report.

use flux_git::{Outcome, PullMode};
use gpui::{Context, Window};

use crate::base::notifications::Notification;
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

/// The remote a pull starts with: the upstream's, otherwise `origin`, otherwise the first.
pub(in crate::git::ui::sync) fn default_remote(
    remotes: &[String],
    upstream_remote: Option<&str>,
) -> Option<usize> {
    upstream_remote
        .and_then(|name| remotes.iter().position(|remote| remote == name))
        .or_else(|| remotes.iter().position(|remote| remote == "origin"))
        .or((!remotes.is_empty()).then_some(0))
}

/// `origin/feature/x` → (`origin`, `feature/x`), by the remotes that exist (a remote's name may
/// not contain `/`, a branch's may; the longest remote name wins).
pub(in crate::git::ui::sync) fn split_remote_branch(
    name: &str,
    remotes: &[String],
) -> Option<(String, String)> {
    remotes
        .iter()
        .filter_map(|remote| {
            let branch = name.strip_prefix(remote.as_str())?.strip_prefix('/')?;
            (!branch.is_empty()).then(|| (remote.clone(), branch.to_string()))
        })
        .max_by_key(|(remote, _)| remote.len())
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

/// The notification of a pull's outcome (`source` — "origin/main", `target` — the current branch).
fn pull_notification(outcome: Outcome, source: &str, target: &str) -> Option<Notification> {
    Some(match outcome {
        Outcome::UpToDate => Notification::info(tr("Already up to date"))
            .body(trf("{0} has nothing {1} doesn't have", &[&source, &target])),
        Outcome::FastForward | Outcome::Done => {
            Notification::success(trf("Pulled {0} into {1}", &[&source, &target]))
        }
        Outcome::Conflicts => Notification::warning(tr("Pull stopped on conflicts"))
            .body(tr("Resolve the conflicts, then commit or continue"))
            .action(tr("Resolve…"), git::ResolveConflicts)
            .action(tr("Abort"), git::AbortOperation),
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_branches_split_by_the_remotes_that_exist() {
        let remotes = vec!["origin".to_string(), "my-fork".to_string()];
        assert_eq!(
            split_remote_branch("origin/feature/x", &remotes),
            Some(("origin".into(), "feature/x".into()))
        );
        assert_eq!(split_remote_branch("gone/main", &remotes), None);
        assert_eq!(split_remote_branch("origin/", &remotes), None);
        assert_eq!(default_remote(&remotes, Some("my-fork")), Some(1));
        assert_eq!(default_remote(&remotes, None), Some(0));
        assert_eq!(default_remote(&[], None), None);
    }
}
