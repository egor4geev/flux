//! Pull: running it, pulling a remote ref and its report.

use flux_git::{Outcome, PullMode};
use gpui::{App, Entity, Window};

use crate::model::sync::{pull_notification, split_remote_branch};
use crate::ui::failures::ask_again;
use crate::{GitEvent, GitStore};
use flux_base::i18n::{tr, trf};

// --- Pull ---

/// Pulls in the background, then reports.
pub fn run_pull(
    git: Entity<GitStore>,
    repo: usize,
    remote: String,
    branch: String,
    mode: PullMode,
    window: &mut Window,
    cx: &mut App,
) {
    let current = git
        .read(cx)
        .current_branch(repo)
        .unwrap_or_else(|| tr("HEAD").to_string());
    let task = git.update(cx, |git, cx| git.pull(repo, &remote, &branch, mode, cx));
    let source = format!("{remote}/{branch}");
    let repeat = git.clone();
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            let conflicts = matches!(result, Ok(Outcome::Conflicts));
            git.update(cx, |git, cx| {
                if let Ok(outcome) = &result
                    && let Some(notification) = pull_notification(*outcome, &source, &current)
                {
                    git.notify(notification, cx);
                }
                if conflicts {
                    git.report(GitEvent::ShowConflicts, cx);
                }
            })
            .ok();
            if let Err(err) = result {
                cx.update(|window, cx| {
                    let on = remote.clone();
                    ask_again(
                        &err,
                        Some(&on),
                        tr("Pull failed"),
                        window,
                        cx,
                        move |window, cx| run_pull(repeat, repo, remote, branch, mode, window, cx),
                    )
                })
                .ok();
            }
        })
        .detach();
}

/// "Pull into 'main' Using Merge / Rebase" of a remote branch in the branches popup.
pub fn pull_ref(
    git: Entity<GitStore>,
    repo: usize,
    name: &str,
    rebase: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let refs = git.read(cx).refs(repo);
    let Some((remote, branch)) = split_remote_branch(name, &refs.remotes) else {
        let message = trf("{0} isn't a branch of a remote", &[&name]);
        return git.update(cx, |git, cx| {
            git.report(GitEvent::Message(message.into()), cx)
        });
    };
    let mode = if rebase {
        PullMode::Rebase
    } else {
        PullMode::Merge
    };
    run_pull(git, repo, remote, branch, mode, window, cx);
}
