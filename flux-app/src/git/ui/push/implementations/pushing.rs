//! Pushing and its report: a rejected push, the question about updating first.

use flux_git::{GitError, Outcome, PushRequest, UpdateMethod};
use gpui::{App, AsyncWindowContext, Entity, Window};

use crate::base::dialog::Dialog;
use crate::base::notifications::Notification;
use crate::base::settings::{self, UpdatePreference};
use crate::git::{self, GitStore};
use crate::i18n::{tr, trf};

/// Pushes one repository in the background and tells how it went. A push rejected because the
/// remote has commits the branch doesn't (someone pushed first) asks, as JetBrains' "Push
/// Rejected", to rebase or merge them first; then the branch is updated and pushed again.
pub(in crate::git::ui::push) fn push_and_report(
    git: Entity<GitStore>,
    repo: usize,
    request: PushRequest,
    window: &mut Window,
    cx: &mut App,
) {
    let task = git.update(cx, |git, cx| git.push(repo, request.clone(), cx));
    // The update can only help when the pushed branch is the current one and goes to its upstream.
    let updatable = {
        let entry = git.read(cx).repos().get(repo);
        let branch = entry.map(|entry| &entry.status.branch);
        branch.is_some_and(|branch| {
            branch.head.as_deref() == Some(request.local_branch.as_str())
                && branch.upstream.as_deref()
                    == Some(format!("{}/{}", request.remote, request.remote_branch).as_str())
        })
    };
    let preference = settings::update_method(cx);
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            let rejected = matches!(&result, Err(err) if is_rejected(err));
            if !(rejected && updatable && !request.force_with_lease) {
                return report_push(&git, &result, cx);
            }
            let Some(method) = ask_update(&request, preference, cx).await else {
                return report_push(&git, &result, cx);
            };
            let update = git.update(cx, |git, cx| git.update(repo, method, cx));
            let Ok(update) = update else {
                return;
            };
            match update.await {
                Ok(updated) if updated.outcome == Outcome::Conflicts => {
                    git.update(cx, |git, cx| {
                        git.notify(
                            Notification::warning(tr("Update stopped on conflicts"))
                                .body(tr("Resolve them, then push again"))
                                .action(tr("Resolve…"), git::ResolveConflicts)
                                .action(tr("Abort"), git::AbortOperation),
                            cx,
                        )
                    })
                    .ok();
                    cx.update(|window, cx| {
                        window.dispatch_action(Box::new(git::ResolveConflicts), cx)
                    })
                    .ok();
                }
                Ok(_) => {
                    let again = git.update(cx, |git, cx| git.push(repo, request, cx));
                    if let Ok(again) = again {
                        let result = again.await;
                        report_push(&git, &result, cx);
                    }
                }
                Err(err) => {
                    git.update(cx, |git, cx| {
                        git.notify_error(tr("Update failed"), &err, cx)
                    })
                    .ok();
                }
            }
        })
        .detach();
}

/// JetBrains' "Push Rejected" question: Rebase, Merge, or Cancel (`None`). The preferred method
/// of Update Project is the first (default) button.
async fn ask_update(
    request: &PushRequest,
    preference: UpdatePreference,
    cx: &mut AsyncWindowContext,
) -> Option<UpdateMethod> {
    let (first, second) = match preference {
        UpdatePreference::Rebase => (UpdateMethod::Rebase, UpdateMethod::Merge),
        UpdatePreference::Merge | UpdatePreference::Ask => {
            (UpdateMethod::Merge, UpdateMethod::Rebase)
        }
    };
    let label = |method: UpdateMethod| match method {
        UpdateMethod::Merge => tr("Merge and Push"),
        UpdateMethod::Rebase => tr("Rebase and Push"),
    };
    let answer = Dialog::warning(trf("Push of {0} was rejected", &[&request.local_branch]))
        .message(trf(
            "{0}/{1} has commits that {2} doesn't have (someone pushed first). Update {2} — rebase your commits on top of them or merge them in — and Flux pushes again.",
            &[&request.remote, &request.remote_branch, &request.local_branch],
        ))
        .primary(label(first))
        .normal(label(second))
        .cancel(tr("Cancel"))
        .show_async(cx)
        .await;
    match answer {
        Some(0) => Some(first),
        Some(1) => Some(second),
        _ => None,
    }
}

/// A push's result in a notification.
fn report_push(
    git: &Entity<GitStore>,
    result: &Result<flux_git::PushResult, GitError>,
    cx: &mut AsyncWindowContext,
) {
    git.update(cx, |git, cx| match result {
        Ok(result) if result.up_to_date => {
            git.notify(Notification::info(tr("Everything is up to date")), cx)
        }
        Ok(result) => git.notify(
            Notification::success(trf("Pushed: {0}", &[&result.summary])),
            cx,
        ),
        Err(err) => git.notify_error(tr("Push failed"), err, cx),
    })
    .ok();
}

/// A push the remote refused because it has commits the branch doesn't (not a permission or a
/// hook problem): the crate puts the porcelain `[rejected] (fetch first)` line into the error, and
/// git's hints from stderr follow ("Updates were rejected because the remote contains work…").
pub(in crate::git::ui::push) fn is_rejected(error: &GitError) -> bool {
    // Hints wrap: "…the tip of your current branch is behind\nhint: its remote counterpart."
    let text = error.details().unwrap_or_default().replace("\nhint: ", " ");
    let refused = text.contains("[rejected]") || text.contains("Updates were rejected");
    refused
        && (text.contains("fetch first")
            || text.contains("non-fast-forward")
            || text.contains("remote contains work")
            || text.contains("behind its remote"))
}
