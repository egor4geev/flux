//! Pushing and its report: a rejected push, the question about updating first.

use flux_git::{GitError, Outcome, PushRequest, UpdateMethod};
use gpui::{App, AsyncWindowContext, Entity, Window};

use crate::model::push::is_rejected;
use crate::ui::failures::ask_again;
use crate::{self as git, GitEvent, GitStore};
use flux_base::dialog::Dialog;
use flux_base::i18n::{tr, trf, trn};
use flux_base::notifications::Notification;
use flux_base::settings::{self, UpdatePreference};

/// Pushes one repository in the background and tells how it went. A push rejected because the
/// remote has commits the branch doesn't (someone pushed first) asks, as JetBrains' "Push
/// Rejected", to rebase or merge them first; then the branch is updated and pushed again.
pub(in crate::ui::push) fn push_and_report(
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
                return report_push(git, repo, request, result, cx);
            }
            // Cancelled: the question has already said that the push was rejected.
            let Some(method) = ask_update(&request, preference, cx).await else {
                return;
            };
            let update = git.update(cx, |git, cx| git.update(repo, method, cx));
            let Ok(update) = update else {
                return;
            };
            match update.await {
                Ok(updated) if updated.outcome == Outcome::Conflicts => {
                    git.update(cx, |git, cx| {
                        git.report(GitEvent::ShowConflicts, cx);
                        git.notify(
                            Notification::warning(tr("Update stopped on conflicts"))
                                .body(tr("Resolve them, then push again"))
                                .action(tr("Resolve…"), git::ResolveConflicts)
                                .action(tr("Abort"), git::AbortOperation),
                            cx,
                        )
                    })
                    .ok();
                }
                Ok(_) => {
                    // Someone may push again in between: then it is asked again.
                    cx.update(|window, cx| push_and_report(git, repo, request, window, cx))
                        .ok();
                }
                Err(err) => {
                    cx.update(|window, cx| {
                        let remote = request.remote.clone();
                        let title = tr("Update failed");
                        ask_again(&err, Some(&remote), title, window, cx, move |window, cx| {
                            push_and_report(git, repo, request, window, cx)
                        })
                    })
                    .ok();
                }
            }
        })
        .detach();
}

/// The server has commits the branch doesn't: merge them, rebase onto them, or leave it (`None`). The method of
/// Update Project chosen in Settings is the main button.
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
    let target = format!("{}/{}", request.remote, request.remote_branch);
    let answer = Dialog::warning(tr("Push rejected"))
        .message(trf(
            "“{0}” has commits you don't have: update the branch, and Flux pushes it again.",
            &[&target],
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

/// A push's result: a notification, or the dialog that can repeat it.
fn report_push(
    git: Entity<GitStore>,
    repo: usize,
    request: PushRequest,
    result: Result<flux_git::PushResult, GitError>,
    cx: &mut AsyncWindowContext,
) {
    let notification = match result {
        Ok(result) => {
            if !result.up_to_date || result.tags > 0 {
                flux_base::telemetry::record(flux_base::telemetry::Metric::GitPush);
            }
            let tags = trn(result.tags, "{n} tag", "{n} tags");
            match (result.up_to_date, result.tags) {
                (true, 0) => Notification::info(tr("Everything is up to date")),
                (true, _) => Notification::success(trf("Pushed: {0}", &[&tags])),
                (false, 0) => Notification::success(trf("Pushed: {0}", &[&result.summary])),
                (false, _) => {
                    Notification::success(trf("Pushed: {0}", &[&result.summary])).body(tags)
                }
            }
        }
        Err(err) => {
            cx.update(|window, cx| {
                let remote = request.remote.clone();
                let title = tr("Push failed");
                ask_again(&err, Some(&remote), title, window, cx, move |window, cx| {
                    push_and_report(git, repo, request, window, cx)
                })
            })
            .ok();
            return;
        }
    };
    git.update(cx, |git, cx| git.notify(notification, cx)).ok();
}
