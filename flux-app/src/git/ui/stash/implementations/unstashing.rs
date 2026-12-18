//! Unstashing, dropping and unstashing to a new branch.

use flux_git::{GitError, Outcome, Stash};
use gpui::{App, AsyncWindowContext, Context, Entity, SharedString, Window};

use crate::base::dialog::Dialog;
use crate::base::input_dialog::InputDialog;
use crate::base::notifications::Notification;
use crate::git::actions::UnstashToBranch;
use crate::git::ui::stash::{stash_label, stash_name, stash_title};
use crate::git::{self, GitStore};
use crate::i18n::{tr, trf, trn};
use crate::workspace::Workspace;

// --- Flows ---

/// Applies (`pop` — and drops) a stash: the result in a notification; conflicts open the Conflicts
/// dialog, and the stash stays in the list.
pub(crate) fn unstash(
    git: Entity<GitStore>,
    repo: usize,
    stash: Stash,
    pop: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let task = git.update(cx, |git, cx| git.unstash(repo, &stash.oid, pop, false, cx));
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            report_unstash(&git, repo, &stash, pop, result, cx).await;
        })
        .detach();
}

/// The notification after an unstash (also of Unstash as Branch).
async fn report_unstash(
    git: &Entity<GitStore>,
    repo: usize,
    stash: &Stash,
    pop: bool,
    result: Result<Outcome, GitError>,
    cx: &mut AsyncWindowContext,
) {
    let name = stash_name(stash);
    let title = stash_title(stash);
    match result {
        Ok(Outcome::Conflicts) => {
            let count = conflicted_count(git, repo, cx).await;
            cx.update(|window, cx| {
                // As in JetBrains IDEs: the Conflicts dialog right away.
                window.dispatch_action(Box::new(git::ResolveConflicts), cx);
                let mut notification = Notification::warning(match count {
                    Some(count) => trf(
                        "Unstash: {0}; the stash is kept",
                        &[&trn(
                            count,
                            "conflicts in {n} file",
                            "conflicts in {n} files",
                        )],
                    ),
                    None => tr("Unstash: conflicts; the stash is kept").to_string(),
                })
                .body(stash_label(stash))
                .action(tr("Resolve…"), git::ResolveConflicts);
                notification = notification.action(
                    tr("Drop Stash"),
                    git::DropStash {
                        repo,
                        oid: stash.oid.clone(),
                    },
                );
                git.update(cx, |git, cx| git.notify(notification, cx));
            })
            .ok();
        }
        Ok(_) => {
            let message = if pop {
                trf("Popped {0}", &[&name])
            } else {
                trf("Applied {0}", &[&name])
            };
            git.update(cx, |git, cx| {
                git.notify(Notification::success(message).body(title), cx)
            })
            .ok();
        }
        Err(err) => {
            git.update(cx, |git, cx| {
                git.notify_error(tr("Couldn't unstash the changes"), &err, cx)
            })
            .ok();
        }
    }
}

/// How many files of a repository are conflicted now (read from git: the hub's status may not be
/// fresh yet).
async fn conflicted_count(
    git: &Entity<GitStore>,
    repo: usize,
    cx: &mut AsyncWindowContext,
) -> Option<usize> {
    let task = git
        .update(cx, |git, cx| {
            git.read(repo, cx, |repo| {
                repo.git()
                    .read_only()
                    .args(["diff", "--name-only", "-z", "--diff-filter=U"])
                    .output_string()
            })
        })
        .ok()?;
    let output = task.await.ok()?;
    let count = output.split('\0').filter(|path| !path.is_empty()).count();
    (count > 0).then_some(count)
}

/// Drop: a question naming the stash, then the stash goes.
pub(crate) fn confirm_drop(
    git: Entity<GitStore>,
    repo: usize,
    stash: Stash,
    window: &mut Window,
    cx: &mut App,
) {
    let name = stash_name(&stash);
    let answer = Dialog::warning(trf("Drop {0}?", &[&name]))
        .message(format!(
            "{}\n\n{}",
            stash_title(&stash),
            tr("The stashed changes will be deleted. This can't be undone.")
        ))
        .danger(tr("Drop"))
        .cancel(tr("Cancel"))
        .show(window, cx);
    cx.spawn(async move |cx| {
        if answer.await != Some(0) {
            return;
        }
        let Ok(task) = git.update(cx, |git, cx| git.drop_stash(repo, &stash.oid, cx)) else {
            return;
        };
        let result = task.await;
        git.update(cx, |git, cx| match result {
            Ok(()) => git.notify(
                Notification::success(trf("Dropped {0}", &[&name])).body(stash_title(&stash)),
                cx,
            ),
            Err(err) => git.notify_error(tr("Couldn't drop the stash"), &err, cx),
        })
        .ok();
    })
    .detach();
}

/// The stash of a repository by its commit, from the hub (read if it isn't yet: `None` then).
fn stash_by_oid(git: &Entity<GitStore>, repo: usize, oid: &str, cx: &mut App) -> Option<Stash> {
    git.update(cx, |git, cx| git.stashes(repo, cx))?
        .iter()
        .find(|stash| stash.oid == oid)
        .cloned()
}

/// Drop of a stash named by its commit (a notification's "Drop Stash"): the stash list is read
/// afresh — the Stash tab may never have been shown — then the question.
pub(in crate::git::ui::stash) fn drop_by_oid(
    git: Entity<GitStore>,
    repo: usize,
    oid: String,
    window: &mut Window,
    cx: &mut App,
) {
    let read = git.update(cx, |git, cx| git.read(repo, cx, flux_git::stashes));
    window
        .spawn(cx, async move |cx| {
            let stash = read
                .await
                .ok()
                .and_then(|stashes| stashes.into_iter().find(|stash| stash.oid == oid));
            cx.update(|window, cx| match stash {
                Some(stash) => confirm_drop(git, repo, stash, window, cx),
                None => {
                    let message = tr("The stash is already gone");
                    git.update(cx, |git, cx| {
                        git.report(git::GitEvent::Message(message.into()), cx)
                    })
                }
            })
            .ok();
        })
        .detach();
}

/// Unstash as Branch…: a name for the new branch (git's rules, not an existing branch), then `git
/// stash branch`.
pub(in crate::git::ui::stash) fn unstash_to_branch(
    workspace: &mut Workspace,
    action: &UnstashToBranch,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().clone();
    let repo = action.repo;
    let Some(stash) = stash_by_oid(&git, repo, &action.oid, cx) else {
        return;
    };
    let refs = git.read(cx).refs(repo);
    let subtitle = trf("from {0}", &[&stash_label(&stash)]);
    workspace.toggle_dialog(window, cx, move |window, cx| {
        let validate_refs = refs.clone();
        InputDialog::new(tr("Unstash as Branch"), tr("Branch name"), window, cx)
            .subtitle(subtitle)
            .confirm_label(tr("Create Branch"))
            .validate(
                move |name, _, _| {
                    flux_git::check_branch_name(name)
                        .map_err(|reason| SharedString::from(tr(reason).to_string()))?;
                    if validate_refs.local(name).is_some() {
                        return Err(trf("Branch “{0}” already exists", &[&name]).into());
                    }
                    Ok(())
                },
                cx,
            )
            .on_confirm(move |name, _, window, cx| {
                let task = git.update(cx, |git, cx| git.stash_branch(repo, &stash.oid, &name, cx));
                window
                    .spawn(cx, async move |cx| {
                        let result = task.await;
                        match result {
                            Ok(Outcome::Conflicts) => {
                                report_unstash(&git, repo, &stash, true, result, cx).await
                            }
                            Ok(_) => {
                                git.update(cx, |git, cx| {
                                    git.notify(
                                        Notification::success(trf(
                                            "Checked out a new branch {0}",
                                            &[&name],
                                        ))
                                        .body(trf(
                                            "with the changes of {0}",
                                            &[&stash_label(&stash)],
                                        )),
                                        cx,
                                    )
                                })
                                .ok();
                            }
                            Err(err) => {
                                git.update(cx, |git, cx| {
                                    git.notify_error(tr("Couldn't unstash as a branch"), &err, cx)
                                })
                                .ok();
                            }
                        }
                    })
                    .detach();
            })
    });
}
