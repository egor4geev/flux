//! The flows: the interactive rebase, editing a message, melding and dropping commits.

use flux_git::GitError;
use gpui::{App, Entity, Window};

use crate::model::rebase::{Loaded, Rewrite, drop_plan, meld_plan, short};
use crate::services::rebase::{load_plan, load_plan_onto, read_drop_plan, read_meld};
use crate::ui::rebase::{OnMessage, busy, notify_error, rewrite};
use crate::{self as git, GitEvent, GitStore};
use flux_base::dialog::Dialog;
use flux_base::i18n::{tr, trf, trn};

/// The commits listed in the Drop question.
const LISTED_COMMITS: usize = 5;

// --- The flows ---

pub fn open_interactive(
    git: Entity<GitStore>,
    repo: usize,
    oid: String,
    open_dialog: impl FnOnce(String, Loaded, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    read_plan(
        git,
        repo,
        move |repo| load_plan(repo, &oid),
        open_dialog,
        window,
        cx,
    )
}

/// The same for the current branch's own commits, onto the branch `onto`.
pub fn open_interactive_onto(
    git: Entity<GitStore>,
    repo: usize,
    onto: String,
    open_dialog: impl FnOnce(String, Loaded, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    read_plan(
        git,
        repo,
        move |repo| load_plan_onto(repo, &onto),
        open_dialog,
        window,
        cx,
    )
}

fn read_plan(
    git: Entity<GitStore>,
    repo: usize,
    load: impl FnOnce(&flux_git::Repo) -> Result<Loaded, GitError> + Send + 'static,
    open_dialog: impl FnOnce(String, Loaded, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    if busy(&git, repo, cx) {
        return;
    }
    let branch = git
        .read(cx)
        .current_branch(repo)
        .unwrap_or_else(|| "HEAD".into());
    let read = git.update(cx, |git, cx| git.read(repo, cx, load));
    window
        .spawn(cx, async move |cx| {
            let loaded = read.await;
            cx.update(|window, cx| match loaded {
                Err(error) => notify_error(&git, tr("Can't rebase from this commit"), &error, cx),
                Ok(loaded) => open_dialog(branch, loaded, window, cx),
            })
            .ok();
        })
        .detach();
}

pub fn edit_message(
    git: Entity<GitStore>,
    repo: usize,
    oid: String,
    open_dialog: impl FnOnce(String, String, OnMessage, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    if busy(&git, repo, cx) {
        return;
    }
    let read = git.update(cx, |git, cx| {
        let oid = oid.clone();
        git.read(repo, cx, move |repo| {
            flux_git::log::commit_details(repo, &oid)
        })
    });
    window
        .spawn(cx, async move |cx| {
            let details = read.await;
            cx.update(|window, cx| {
                let details = match details {
                    Ok(details) => details,
                    Err(error) => {
                        return notify_error(&git, tr("Couldn't read the commit"), &error, cx);
                    }
                };
                let subtitle = format!("{} · {}", short(&oid), details.commit.summary);
                let confirm_git = git.clone();
                let on_confirm: OnMessage = Box::new(move |message, window, cx| {
                    let target = oid.clone();
                    rewrite(
                        confirm_git,
                        repo,
                        oid,
                        Rewrite::Reword,
                        move |repo| flux_git::rebase::reword(repo, &target, &message),
                        window,
                        cx,
                    );
                });
                open_dialog(subtitle, details.message, on_confirm, window, cx);
            })
            .ok();
        })
        .detach();
}

pub fn meld(
    git: Entity<GitStore>,
    action: git::MeldCommits,
    open_dialog: impl FnOnce(String, String, String, OnMessage, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let repo = action.repo;
    if busy(&git, repo, cx) {
        return;
    }
    let read = git.update(cx, |git, cx| {
        let (target, oids) = (action.target.clone(), action.oids.clone());
        git.read(repo, cx, move |repo| read_meld(repo, &target, &oids))
    });
    window
        .spawn(cx, async move |cx| {
            let read = read.await;
            cx.update(|window, cx| {
                let meld = match read {
                    Ok(meld) => meld,
                    Err(error) => {
                        return notify_error(&git, tr("Can't meld these commits"), &error, cx);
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
                let run_git = git.clone();
                let run = move |message: Option<String>, window: &mut Window, cx: &mut App| {
                    let Some(plan) = meld_plan(
                        &meld.plan,
                        &action.target,
                        &action.oids,
                        action.squash,
                        message,
                    ) else {
                        return run_git.update(cx, |git, cx| {
                            git.report(
                                GitEvent::Message(
                                    tr("These commits aren't on the current branch").into(),
                                ),
                                cx,
                            )
                        });
                    };
                    let oldest = plan
                        .first()
                        .map(|entry| entry.oid.clone())
                        .unwrap_or_default();
                    let onto = meld.onto.clone();
                    rewrite(
                        run_git,
                        repo,
                        oldest,
                        kind,
                        move |repo| {
                            flux_git::rebase::interactive_rebase(repo, onto.as_deref(), &plan, true)
                        },
                        window,
                        cx,
                    );
                };
                if !action.squash {
                    return run(None, window, cx);
                }
                let joined = meld
                    .messages
                    .iter()
                    .map(|message| message.trim_end())
                    .collect::<Vec<_>>()
                    .join("\n\n");
                let title = trn(count + 1, "Squash {n} Commit", "Squash {n} Commits");
                let subtitle = trf("Into {0}", &[&short(&target)]);
                let on_confirm: OnMessage =
                    Box::new(move |message, window, cx| run(Some(message), window, cx));
                open_dialog(title, subtitle, joined, on_confirm, window, cx);
            })
            .ok();
        })
        .detach();
}

pub fn drop_commits(
    git: Entity<GitStore>,
    repo: usize,
    oids: Vec<String>,
    window: &mut Window,
    cx: &mut App,
) {
    if busy(&git, repo, cx) || oids.is_empty() {
        return;
    }
    let read = git.update(cx, |git, cx| {
        let oldest = oids.last().cloned().unwrap_or_default();
        git.read(repo, cx, move |repo| read_drop_plan(repo, &oldest))
    });
    window
        .spawn(cx, async move |cx| {
            let read = read.await;
            let Ok(answer) = cx.update(|window, cx| {
                let (plan, onto) = match read {
                    Ok(read) => read,
                    Err(error) => {
                        notify_error(&git, tr("Can't drop these commits"), &error, cx);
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
                let answer =
                    Dialog::warning(trn(oids.len(), "Drop {n} commit?", "Drop {n} commits?"))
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
            cx.update(|window, cx| {
                let plan = drop_plan(&plan, &oids);
                let oldest = plan
                    .first()
                    .map(|entry| entry.oid.clone())
                    .unwrap_or_default();
                rewrite(
                    git,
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
