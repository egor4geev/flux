//! The flows: the interactive rebase, editing a message, melding and dropping commits.

use flux_git::GitError;
use gpui::{Context, Window};

use crate::base::dialog::Dialog;
use crate::git;
use crate::git::ui::rebase::{
    MeldPlan, MessageDialog, RebaseDialog, Rewrite, busy, drop_plan, load_plan, meld_plan,
    notify_error, rewrite, short,
};
use crate::i18n::{tr, trf, trn};
use crate::workspace::Workspace;

/// The commits listed in the Drop question.
const LISTED_COMMITS: usize = 5;

// --- The flows ---

pub(in crate::git::ui::rebase) fn open_interactive(
    workspace: &mut Workspace,
    repo: usize,
    oid: String,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if busy(workspace, repo, cx) {
        return;
    }
    let git = workspace.git().clone();
    let branch = git
        .read(cx)
        .current_branch(repo)
        .unwrap_or_else(|| "HEAD".into());
    let read = git.update(cx, |git, cx| {
        let oid = oid.clone();
        git.read(repo, cx, move |repo| load_plan(repo, &oid))
    });
    cx.spawn_in(window, async move |this, cx| {
        let loaded = read.await;
        this.update_in(cx, |this, window, cx| match loaded {
            Err(error) => notify_error(this, tr("Can't rebase from this commit"), &error, cx),
            Ok(loaded) => {
                let workspace = cx.entity().downgrade();
                this.toggle_dialog(window, cx, move |window, cx| {
                    RebaseDialog::new(workspace, repo, branch, loaded, window, cx)
                });
            }
        })
        .ok();
    })
    .detach();
}

pub(in crate::git::ui::rebase) fn edit_message(
    workspace: &mut Workspace,
    repo: usize,
    oid: String,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if busy(workspace, repo, cx) {
        return;
    }
    let read = workspace.git().update(cx, |git, cx| {
        let oid = oid.clone();
        git.read(repo, cx, move |repo| {
            flux_git::log::commit_details(repo, &oid)
        })
    });
    cx.spawn_in(window, async move |this, cx| {
        let details = read.await;
        this.update_in(cx, |this, window, cx| {
            let details = match details {
                Ok(details) => details,
                Err(error) => {
                    return notify_error(this, tr("Couldn't read the commit"), &error, cx);
                }
            };
            let subtitle = format!("{} · {}", short(&oid), details.commit.summary);
            let workspace = cx.entity().downgrade();
            this.toggle_dialog(window, cx, move |window, cx| {
                MessageDialog::new(
                    tr("Edit Commit Message"),
                    subtitle,
                    &details.message,
                    tr("OK"),
                    window,
                    cx,
                )
                .on_confirm(move |message, window, cx| {
                    workspace
                        .update(cx, |this, cx| {
                            let target = oid.clone();
                            rewrite(
                                this,
                                repo,
                                oid,
                                Rewrite::Reword,
                                move |repo| flux_git::rebase::reword(repo, &target, &message),
                                window,
                                cx,
                            )
                        })
                        .ok();
                })
            });
        })
        .ok();
    })
    .detach();
}

fn read_meld(repo: &flux_git::Repo, target: &str, oids: &[String]) -> Result<MeldPlan, GitError> {
    // The oldest of `oids` is the last one; the target may be older still.
    let oldest = oids.last().map(String::as_str).unwrap_or(target);
    let mut from = oldest.to_string();
    let mut plan = flux_git::rebase::rebase_plan(repo, oldest)?;
    if !plan.iter().any(|entry| entry.oid == target) {
        from = target.to_string();
        plan = flux_git::rebase::rebase_plan(repo, target)?;
    }
    let onto = flux_git::branch::resolve(repo, &format!("{from}^"))?;
    // The target's message first, then the others oldest first.
    let mut messages = Vec::new();
    for entry in &plan {
        if entry.oid == target || oids.contains(&entry.oid) {
            let message = flux_git::log::commit_details(repo, &entry.oid)?.message;
            if entry.oid == target {
                messages.insert(0, message);
            } else {
                messages.push(message);
            }
        }
    }
    Ok(MeldPlan {
        plan,
        onto,
        messages,
    })
}

pub(in crate::git::ui::rebase) fn meld(
    workspace: &mut Workspace,
    action: git::MeldCommits,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let repo = action.repo;
    if busy(workspace, repo, cx) {
        return;
    }
    let read = workspace.git().update(cx, |git, cx| {
        let (target, oids) = (action.target.clone(), action.oids.clone());
        git.read(repo, cx, move |repo| read_meld(repo, &target, &oids))
    });
    cx.spawn_in(window, async move |this, cx| {
        let read = read.await;
        this.update_in(cx, |this, window, cx| {
            let meld = match read {
                Ok(meld) => meld,
                Err(error) => {
                    return notify_error(this, tr("Can't meld these commits"), &error, cx);
                }
            };
            let count = action
                .oids
                .iter()
                .filter(|oid| **oid != action.target)
                .count();
            let kind = Rewrite::Meld {
                squash: action.squash,
                count,
            };
            let target = action.target.clone();
            let run = move |this: &mut Workspace,
                            message: Option<String>,
                            window: &mut Window,
                            cx: &mut Context<Workspace>| {
                let Some(plan) = meld_plan(
                    &meld.plan,
                    &action.target,
                    &action.oids,
                    action.squash,
                    message,
                ) else {
                    return this
                        .show_message(tr("These commits aren't on the current branch").into(), cx);
                };
                let oldest = plan
                    .first()
                    .map(|entry| entry.oid.clone())
                    .unwrap_or_default();
                let onto = meld.onto.clone();
                rewrite(
                    this,
                    repo,
                    oldest,
                    kind,
                    move |repo| {
                        flux_git::rebase::interactive_rebase(repo, onto.as_deref(), &plan, true)
                    },
                    window,
                    cx,
                )
            };
            if !action.squash {
                return run(this, None, window, cx);
            }
            let joined = meld
                .messages
                .iter()
                .map(|message| message.trim_end())
                .collect::<Vec<_>>()
                .join("\n\n");
            let subtitle = trf("Into {0}", &[&short(&target)]);
            let workspace = cx.entity().downgrade();
            this.toggle_dialog(window, cx, move |window, cx| {
                MessageDialog::new(
                    trn(count + 1, "Squash {n} Commit", "Squash {n} Commits"),
                    subtitle,
                    &joined,
                    tr("Squash"),
                    window,
                    cx,
                )
                .on_confirm(move |message, window, cx| {
                    workspace
                        .update(cx, |this, cx| run(this, Some(message), window, cx))
                        .ok();
                })
            });
        })
        .ok();
    })
    .detach();
}

pub(in crate::git::ui::rebase) fn drop_commits(
    workspace: &mut Workspace,
    repo: usize,
    oids: Vec<String>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if busy(workspace, repo, cx) || oids.is_empty() {
        return;
    }
    let read = workspace.git().update(cx, |git, cx| {
        let oldest = oids.last().cloned().unwrap_or_default();
        git.read(repo, cx, move |repo| {
            let plan = flux_git::rebase::rebase_plan(repo, &oldest)?;
            let onto = flux_git::branch::resolve(repo, &format!("{oldest}^"))?;
            Ok((plan, onto))
        })
    });
    cx.spawn_in(window, async move |this, cx| {
        let read = read.await;
        let Ok(answer) = this.update_in(cx, |this, window, cx| {
            let (plan, onto) = match read {
                Ok(read) => read,
                Err(error) => {
                    notify_error(this, tr("Can't drop these commits"), &error, cx);
                    return None;
                }
            };
            let listed: Vec<String> = plan
                .iter()
                .rev()
                .filter(|entry| oids.contains(&entry.oid))
                .take(LISTED_COMMITS)
                .map(|entry| format!("{} {}", short(&entry.oid), entry.summary))
                .collect();
            let mut detail = listed.join("\n");
            if oids.len() > LISTED_COMMITS {
                detail.push('\n');
                detail.push_str(&trf("and {0} more", &[&(oids.len() - LISTED_COMMITS)]));
            }
            let answer = Dialog::warning(trn(oids.len(), "Drop {n} commit?", "Drop {n} commits?"))
                .details(detail)
                .danger(tr("Drop"))
                .cancel(tr("Cancel"))
                .show(window, cx);
            Some((answer, plan, onto))
        }) else {
            return;
        };
        let Some((answer, plan, onto)) = answer else {
            return;
        };
        if answer.await != Some(0) {
            return;
        }
        this.update_in(cx, |this, window, cx| {
            let plan = drop_plan(&plan, &oids);
            let oldest = plan
                .first()
                .map(|entry| entry.oid.clone())
                .unwrap_or_default();
            rewrite(
                this,
                repo,
                oldest,
                Rewrite::Drop { count: oids.len() },
                move |repo| {
                    flux_git::rebase::interactive_rebase(repo, onto.as_deref(), &plan, true)
                },
                window,
                cx,
            )
        })
        .ok();
    })
    .detach();
}
