//! Deleting a branch or a tag, restoring a deleted branch.

use flux_git::{GitError, RefKind};
use gpui::{App, Context, Entity, Task, Window};

use crate::base::dialog::Dialog;
use crate::base::notifications::Notification;
use crate::git::services::branches::dialogs as branches_services;
use crate::git::ui::branches::dialogs::{current_label, notify, notify_error, titled};
use crate::git::{self, GitStore};
use crate::i18n::{tr, trf};

/// How many unmerged commits the delete question names.
const LISTED_COMMITS: usize = 10;

// --- Delete and restore ---

pub fn delete_ref(
    git: Entity<GitStore>,
    repo: usize,
    name: String,
    kind: RefKind,
    window: &mut Window,
    cx: &mut App,
) {
    match kind {
        RefKind::Local => delete_branch(git, repo, name, false, window, cx),
        RefKind::Remote => ask_delete_remote(git, repo, name, window, cx),
        RefKind::Tag => delete_tag(git, repo, name, window, cx),
    }
}

fn delete_branch(
    git: Entity<GitStore>,
    repo: usize,
    name: String,
    force: bool,
    window: &mut Window,
    cx: &mut App,
) {
    {
        let store = git.read(cx);
        if store.current_branch(repo).as_deref() == Some(name.as_str()) {
            let title = titled(
                store,
                repo,
                tr("The current branch can't be deleted").into(),
            );
            return notify(
                &git,
                Notification::warning(title)
                    .body(tr("Check out another branch first."))
                    .transient(),
                cx,
            );
        }
    }
    let task = git.update(cx, |git, cx| git.delete_branch(repo, &name, force, cx));
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            cx.update(|window, cx| match result {
                Ok(deleted) => {
                    let title = titled(
                        git.read(cx),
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
                    notify(&git, notification, cx);
                }
                Err(error) if !force && flux_git::is_not_fully_merged(&error) => {
                    ask_force_delete(git, repo, name, window, cx)
                }
                Err(error) => notify_error(&git, repo, tr("Branch not deleted"), &error, cx),
            })
            .ok();
        })
        .detach();
}

/// JetBrains' question for a branch with commits found nowhere else: they are listed.
fn ask_force_delete(
    git: Entity<GitStore>,
    repo: usize,
    name: String,
    window: &mut Window,
    cx: &mut App,
) {
    let into = current_label(git.read(cx), repo);
    let task = git.update(cx, |git, cx| git.unmerged_commits(repo, &name, &into, cx));
    window
        .spawn(cx, async move |cx| {
            let commits = task.await.unwrap_or_default();
            let Ok(answer) = cx.update(|window, cx| {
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
            }) else {
                return;
            };
            if answer.await == Some(0) {
                cx.update(|window, cx| delete_branch(git, repo, name, true, window, cx))
                    .ok();
            }
        })
        .detach();
}

fn ask_delete_remote(
    git: Entity<GitStore>,
    repo: usize,
    name: String,
    window: &mut Window,
    cx: &mut App,
) {
    let oid = git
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
    window
        .spawn(cx, async move |cx| {
            if answer.await != Some(0) {
                return;
            }
            let Ok(task) = git.update(cx, |git, cx| git.delete_remote_branch(repo, &name, cx))
            else {
                return;
            };
            let result = task.await;
            cx.update(|_, cx| match result {
                Ok(()) => {
                    let title = titled(
                        git.read(cx),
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
                    notify(&git, notification, cx)
                }
                Err(error) => notify_error(&git, repo, tr("Remote branch not deleted"), &error, cx),
            })
            .ok();
        })
        .detach();
}

fn delete_tag(git: Entity<GitStore>, repo: usize, name: String, window: &mut Window, cx: &mut App) {
    let task = git.update(cx, |git, cx| git.delete_tag(repo, &name, cx));
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            cx.update(|_, cx| match result {
                Ok(oid) => {
                    let title = titled(git.read(cx), repo, trf("Deleted tag '{0}'", &[&name]));
                    let notification = Notification::info(title).action(
                        tr("Restore"),
                        git::RestoreRef {
                            repo,
                            name: name.clone(),
                            oid,
                            kind: RefKind::Tag,
                        },
                    );
                    notify(&git, notification, cx)
                }
                Err(error) => notify_error(&git, repo, tr("Tag not deleted"), &error, cx),
            })
            .ok();
        })
        .detach();
}

pub fn restore_ref(
    git: Entity<GitStore>,
    repo: usize,
    name: String,
    oid: String,
    kind: RefKind,
    window: &mut Window,
    cx: &mut App,
) {
    let task = git.update(cx, |git, cx| match kind {
        RefKind::Local => git.restore_branch(repo, &name, &oid, cx),
        RefKind::Tag => git.restore_tag(repo, &name, &oid, cx),
        RefKind::Remote => restore_remote_branch(git, repo, &name, &oid, cx),
    });
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            cx.update(|_, cx| match result {
                Ok(()) => {
                    let title = match kind {
                        RefKind::Local => trf("Restored branch '{0}'", &[&name]),
                        RefKind::Remote => trf("Restored remote branch '{0}'", &[&name]),
                        RefKind::Tag => trf("Restored tag '{0}'", &[&name]),
                    };
                    let title = titled(git.read(cx), repo, title);
                    notify(&git, Notification::success(title), cx)
                }
                Err(error) => notify_error(&git, repo, tr("Restore failed"), &error, cx),
            })
            .ok();
        })
        .detach();
}

/// Restoring a deleted remote branch: its commit is pushed back under its name. (A tag comes back
/// through `GitStore::restore_tag`, with the tag object `delete_tag` returned.)
fn restore_remote_branch(
    git: &mut GitStore,
    repo: usize,
    remote_branch: &str,
    oid: &str,
    cx: &mut Context<GitStore>,
) -> Task<Result<(), GitError>> {
    let (remote_branch, oid) = (remote_branch.to_string(), oid.to_string());
    git.run(repo, tr("Restoring the remote branch…"), cx, move |repo| {
        branches_services::restore_remote_branch(repo, &remote_branch, &oid)
    })
}
