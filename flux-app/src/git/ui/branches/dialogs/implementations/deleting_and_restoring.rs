//! Deleting a branch or a tag, restoring a deleted branch.

use flux_git::{GitError, RefKind};
use gpui::{Context, Task, Window};

use crate::base::dialog::Dialog;
use crate::base::notifications::Notification;
use crate::git::ui::branches::dialogs::{current_label, notify, notify_error, titled};
use crate::git::{self, GitStore};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

/// How many unmerged commits the delete question names.
const LISTED_COMMITS: usize = 10;

// --- Delete and restore ---

pub(in crate::git::ui::branches::dialogs) fn delete_ref(
    workspace: &mut Workspace,
    repo: usize,
    name: String,
    kind: RefKind,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    match kind {
        RefKind::Local => delete_branch(workspace, repo, name, false, window, cx),
        RefKind::Remote => ask_delete_remote(workspace, repo, name, window, cx),
        RefKind::Tag => delete_tag(workspace, repo, name, window, cx),
    }
}

fn delete_branch(
    workspace: &mut Workspace,
    repo: usize,
    name: String,
    force: bool,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().read(cx);
    if git.current_branch(repo).as_deref() == Some(name.as_str()) {
        let title = titled(git, repo, tr("The current branch can't be deleted").into());
        return notify(
            workspace,
            Notification::warning(title)
                .body(tr("Check out another branch first."))
                .transient(),
            cx,
        );
    }
    let task = workspace
        .git()
        .update(cx, |git, cx| git.delete_branch(repo, &name, force, cx));
    cx.spawn_in(window, async move |this, cx| {
        let result = task.await;
        this.update_in(cx, |this, window, cx| match result {
            Ok(deleted) => {
                let title = titled(
                    this.git().read(cx),
                    repo,
                    trf("Deleted branch '{0}'", &[&deleted.name]),
                );
                let mut notification = Notification::info(title).action(
                    tr("Restore"),
                    git::RestoreRef {
                        repo,
                        name: deleted.name.clone(),
                        oid: deleted.oid.clone(),
                        kind: RefKind::Local,
                    },
                );
                if let Some(upstream) = deleted.upstream {
                    notification = notification.action(
                        tr("Delete Tracked Branch"),
                        git::DeleteRef {
                            repo,
                            name: upstream,
                            kind: RefKind::Remote,
                        },
                    );
                }
                notify(this, notification, cx);
            }
            Err(error) if !force && flux_git::is_not_fully_merged(&error) => {
                ask_force_delete(this, repo, name, window, cx)
            }
            Err(error) => notify_error(this, repo, tr("Branch not deleted"), &error, cx),
        })
        .ok();
    })
    .detach();
}

/// JetBrains' question for a branch with commits found nowhere else: they are listed.
fn ask_force_delete(
    workspace: &mut Workspace,
    repo: usize,
    name: String,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let into = current_label(workspace.git().read(cx), repo);
    let task = workspace
        .git()
        .update(cx, |git, cx| git.unmerged_commits(repo, &name, &into, cx));
    cx.spawn_in(window, async move |this, cx| {
        let commits = task.await.unwrap_or_default();
        let answer = this.update_in(cx, |_, window, cx| {
            let mut lines: Vec<String> = commits
                .iter()
                .take(LISTED_COMMITS)
                .map(|commit| format!("{}  {}", commit.short, commit.summary))
                .collect();
            if commits.len() > LISTED_COMMITS {
                lines.push(trf("and {0} more", &[&(commits.len() - LISTED_COMMITS)]));
            }
            Dialog::warning(trf(
                "Branch '{0}' is not fully merged into '{1}'",
                &[&name, &into],
            ))
            .message(tr(
                "Deleting it loses these commits (Restore brings the branch back).",
            ))
            .details(lines.join("\n"))
            .danger(tr("Delete"))
            .cancel(tr("Cancel"))
            .show(window, cx)
        });
        let Ok(answer) = answer else {
            return;
        };
        if answer.await == Some(0) {
            this.update_in(cx, |this, window, cx| {
                delete_branch(this, repo, name, true, window, cx)
            })
            .ok();
        }
    })
    .detach();
}

fn ask_delete_remote(
    workspace: &mut Workspace,
    repo: usize,
    name: String,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let oid = workspace
        .git()
        .read(cx)
        .refs(repo)
        .remote(&name)
        .map(|branch| branch.oid.clone());
    let answer = Dialog::warning(trf("Delete remote branch '{0}'?", &[&name]))
        .message(tr(
            "The branch is deleted on the server, for everyone who works with it.",
        ))
        .danger(tr("Delete"))
        .cancel(tr("Cancel"))
        .show(window, cx);
    cx.spawn_in(window, async move |this, cx| {
        if answer.await != Some(0) {
            return;
        }
        let task = this.update(cx, |this, cx| {
            this.git()
                .update(cx, |git, cx| git.delete_remote_branch(repo, &name, cx))
        });
        let Ok(task) = task else {
            return;
        };
        let result = task.await;
        this.update(cx, |this, cx| match result {
            Ok(()) => {
                let title = titled(
                    this.git().read(cx),
                    repo,
                    trf("Deleted remote branch '{0}'", &[&name]),
                );
                let mut notification = Notification::info(title);
                if let Some(oid) = oid {
                    notification = notification.action(
                        tr("Restore"),
                        git::RestoreRef {
                            repo,
                            name: name.clone(),
                            oid,
                            kind: RefKind::Remote,
                        },
                    );
                }
                notify(this, notification, cx)
            }
            Err(error) => notify_error(this, repo, tr("Remote branch not deleted"), &error, cx),
        })
        .ok();
    })
    .detach();
}

fn delete_tag(
    workspace: &mut Workspace,
    repo: usize,
    name: String,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let task = workspace
        .git()
        .update(cx, |git, cx| git.delete_tag(repo, &name, cx));
    cx.spawn_in(window, async move |this, cx| {
        let result = task.await;
        this.update(cx, |this, cx| match result {
            Ok(oid) => {
                let title = titled(
                    this.git().read(cx),
                    repo,
                    trf("Deleted tag '{0}'", &[&name]),
                );
                let notification = Notification::info(title).action(
                    tr("Restore"),
                    git::RestoreRef {
                        repo,
                        name: name.clone(),
                        oid,
                        kind: RefKind::Tag,
                    },
                );
                notify(this, notification, cx)
            }
            Err(error) => notify_error(this, repo, tr("Tag not deleted"), &error, cx),
        })
        .ok();
    })
    .detach();
}

pub(in crate::git::ui::branches::dialogs) fn restore_ref(
    workspace: &mut Workspace,
    action: &git::RestoreRef,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let (repo, name, oid) = (action.repo, action.name.clone(), action.oid.clone());
    let task = workspace.git().update(cx, |git, cx| match action.kind {
        RefKind::Local => git.restore_branch(repo, &name, &oid, cx),
        RefKind::Tag => git.restore_tag(repo, &name, &oid, cx),
        RefKind::Remote => git.restore_remote_branch(repo, &name, &oid, cx),
    });
    let kind = action.kind;
    cx.spawn_in(window, async move |this, cx| {
        let result = task.await;
        this.update(cx, |this, cx| match result {
            Ok(()) => {
                let title = match kind {
                    RefKind::Local => trf("Restored branch '{0}'", &[&name]),
                    RefKind::Remote => trf("Restored remote branch '{0}'", &[&name]),
                    RefKind::Tag => trf("Restored tag '{0}'", &[&name]),
                };
                let title = titled(this.git().read(cx), repo, title);
                notify(this, Notification::success(title), cx)
            }
            Err(error) => notify_error(this, repo, tr("Restore failed"), &error, cx),
        })
        .ok();
    })
    .detach();
}

/// Restoring a deleted remote branch: its commit is pushed back under its name. (A tag comes back
/// through `GitStore::restore_tag`, with the tag object `delete_tag` returned.)
impl GitStore {
    fn restore_remote_branch(
        &mut self,
        repo: usize,
        remote_branch: &str,
        oid: &str,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), GitError>> {
        let (remote_branch, oid) = (remote_branch.to_string(), oid.to_string());
        self.run(repo, tr("Restoring the remote branch…"), cx, move |repo| {
            let remotes = flux_git::remotes(repo)?;
            let (remote, branch) = remotes
                .iter()
                .find_map(|remote| {
                    let branch = remote_branch
                        .strip_prefix(remote.name.as_str())?
                        .strip_prefix('/')?;
                    Some((remote.name.clone(), branch.to_string()))
                })
                .ok_or_else(|| GitError::Failed {
                    command: "git push".into(),
                    message: format!("No remote for {remote_branch}"),
                })?;
            repo.git()
                .arg("push")
                .arg(&remote)
                .arg(format!("{oid}:refs/heads/{branch}"))
                .output()
                .map(drop)
        })
    }
}
