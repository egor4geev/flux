//! Only a handle returned by our own creation can authorize cleanup.
use super::Workspace;
use crate::agents::{
    AgentStore,
    session::{AgentSession, SessionEvent},
};
use crate::base::{
    dialog::Dialog,
    notifications::Notification,
    settings::{self, SubagentWorktree},
};
use crate::i18n::{tr, trf};
use flux_git::{Repo, WorktreeHandle};
use gpui::{App, AppContext, Context, Entity, Window};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn create(root: PathBuf, settings: Option<PathBuf>) -> Result<WorktreeHandle, String> {
    let repo = Repo::discover(&root).ok_or("No Git repository.")?;
    let dir = settings
        .and_then(|p| p.parent().map(|d| d.join("subagent-worktrees")))
        .ok_or("Missing storage directory.")?;
    let branch = format!(
        "flux-agent-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    flux_git::create_unique_worktree(&repo, &dir.join(&branch), &branch, None)
        .map_err(|e| e.to_string())
}

fn inactive(store: &AgentStore, child: &Entity<AgentSession>, cx: &App) -> bool {
    child.read(cx).is_idle_for_mailbox()
        && store.mailbox_queue_len(&AgentStore::mailbox_address(child, cx)) == 0
}

pub(super) fn watch(
    child: &Entity<AgentSession>,
    handle: WorktreeHandle,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let mut handle = Some(handle);
    cx.subscribe_in(
        child,
        window,
        move |workspace, child, event: &SessionEvent, window, cx| {
            if !matches!(
                event,
                SessionEvent::Idle | SessionEvent::Exited | SessionEvent::Unsent(_)
            ) || !inactive(workspace.claude.read(cx), child, cx)
            {
                return;
            }
            let Some(tree) = handle.take() else { return };
            let answer = match settings::agents(cx).subagent_worktree {
                SubagentWorktree::Keep => return,
                SubagentWorktree::Delete => None,
                SubagentWorktree::Ask => Some(
                    Dialog::warning(trf(
                        "Keep the worktree for “{0}”?",
                        &[&child.read(cx).title()],
                    ))
                    .message(tr(
                        "Deleting the worktree also deletes its branch and uncommitted changes.",
                    ))
                    .details(format!("{}\n{}", tree.branch, tree.path.display()))
                    .danger(tr("Delete worktree"))
                    .cancel(tr("Keep worktree"))
                    .show(window, cx),
                ),
            };
            let child = child.clone();
            cx.spawn(async move |this, cx| {
                if let Some(answer) = answer
                    && answer.await != Some(0)
                {
                    return;
                }
                let _ = this.update(cx, |workspace, cx| {
                    if inactive(workspace.claude.read(cx), &child, cx) {
                        child.update(cx, |s, cx| {
                            s.close_subagent_launch(tr("Subagent worktree closed").into(), cx)
                        });
                        remove(tree, cx);
                    }
                });
            })
            .detach()
        },
    )
    .detach();
}

fn delete(tree: WorktreeHandle) -> Result<(), String> {
    let repo = Repo::discover(&tree.repo_root).ok_or("No Git repository.")?;
    let owned = tree.created_branch
        && flux_git::list_worktrees(&repo)
            .map_err(|e| e.to_string())?
            .iter()
            .any(|entry| {
                !entry.is_main
                    && entry.path == tree.path
                    && entry.branch.as_ref() == Some(&tree.branch)
            });
    if !owned {
        return Err("Worktree ownership changed.".into());
    }
    flux_git::remove_worktree(&repo, &tree.path, true).map_err(|e| e.to_string())?;
    flux_git::branch::delete_branch(&repo, &tree.branch, true).map_err(|e| e.to_string())?;
    Ok(())
}

pub(super) fn remove(tree: WorktreeHandle, cx: &mut Context<Workspace>) {
    let task = cx.background_spawn(async move { delete(tree) });
    cx.spawn(async move |this, cx| {
        if let Err(error) = task.await {
            let _ = this.update(cx, |workspace, cx| {
                workspace.notify(
                    Notification::error(tr("Could not delete worktree")).body(error),
                    cx,
                )
            });
        }
    })
    .detach();
}
