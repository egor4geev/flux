//! Merging and rebasing onto a branch, and their report.

use flux_git::{GitError, Outcome};
use gpui::{Context, Task, Window};

use crate::base::notifications::Notification;
use crate::git;
use crate::git::ui::branches::dialogs::{
    Integration, checkout_remote, current_label, notify, notify_error, titled, untracked_in_the_way,
};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

// --- Merge and rebase ---

/// Merges `name` into the current branch.
pub(in crate::git::ui::branches::dialogs) fn merge(
    workspace: &mut Workspace,
    repo: usize,
    name: String,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let into = current_label(workspace.git().read(cx), repo);
    let task = workspace
        .git()
        .update(cx, |git, cx| git.merge(repo, &name, cx));
    integrate(task, repo, Integration::Merge { name, into }, window, cx);
}

/// Rebases the current branch onto `onto`.
pub(in crate::git::ui::branches::dialogs) fn rebase(
    workspace: &mut Workspace,
    repo: usize,
    onto: String,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let branch = current_label(workspace.git().read(cx), repo);
    let task = workspace
        .git()
        .update(cx, |git, cx| git.rebase(repo, &onto, None, cx));
    integrate(task, repo, Integration::Rebase { branch, onto }, window, cx);
}

/// Checks out `branch` and rebases it onto `onto`: a local branch in one go; a remote one is checked
/// out as a local branch first.
pub(in crate::git::ui::branches::dialogs) fn checkout_and_rebase(
    workspace: &mut Workspace,
    repo: usize,
    branch: String,
    onto: String,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let refs = workspace.git().read(cx).refs(repo);
    if refs.remote(&branch).is_some() && refs.local(&branch).is_none() {
        return checkout_remote(workspace, repo, branch, Some(onto), window, cx);
    }
    let task = workspace.git().update(cx, |git, cx| {
        git.rebase(repo, &onto, Some(branch.clone()), cx)
    });
    integrate(task, repo, Integration::Rebase { branch, onto }, window, cx);
}

/// Waits for a merge or a rebase and tells how it went.
pub(in crate::git::ui::branches::dialogs) fn integrate(
    task: Task<Result<Outcome, GitError>>,
    repo: usize,
    kind: Integration,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    cx.spawn_in(window, async move |this, cx| {
        let result = task.await;
        this.update_in(cx, |this, window, cx| {
            report_integration(this, repo, kind, result, window, cx)
        })
        .ok();
    })
    .detach();
}

fn report_integration(
    workspace: &mut Workspace,
    repo: usize,
    kind: Integration,
    result: Result<Outcome, GitError>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let outcome = match result {
        Ok(outcome) => outcome,
        Err(error) => {
            if let Some(blocked) = flux_git::blocked_by(&error)
                && !blocked.untracked.is_empty()
            {
                return untracked_in_the_way(&blocked.untracked, window, cx);
            }
            let title = match kind {
                Integration::Merge { .. } => tr("Merge failed"),
                Integration::Rebase { .. } => tr("Rebase failed"),
                Integration::Update { .. } => tr("Update failed"),
            };
            return notify_error(workspace, repo, title, &error, cx);
        }
    };
    if outcome == Outcome::Conflicts {
        crate::git::conflicts_dialog::show_conflicts(workspace, window, cx);
        let (title, body, abort) = match &kind {
            Integration::Rebase { branch, onto } => (
                trf(
                    "Rebase of '{0}' onto '{1}' stopped on conflicts",
                    &[branch, onto],
                ),
                tr("Resolve the conflicts, then continue the rebase."),
                tr("Abort Rebase"),
            ),
            Integration::Merge { name, into }
            | Integration::Update {
                name: into,
                from: name,
            } => (
                trf(
                    "Merge of '{0}' into '{1}' stopped on conflicts",
                    &[name, into],
                ),
                tr("Resolve the conflicts, then commit the merge."),
                tr("Abort Merge"),
            ),
        };
        let title = titled(workspace.git().read(cx), repo, title);
        let notification = Notification::warning(title)
            .body(body)
            .action(tr("Resolve…"), git::ResolveConflicts)
            .action(abort, git::AbortRepoOperation { repo });
        return notify(workspace, notification, cx);
    }
    let notification = match (&kind, outcome) {
        (Integration::Update { name, from }, _) => Notification::success(trf(
            "Checked out '{0}' and updated it from '{1}'",
            &[name, from],
        )),
        (Integration::Merge { name, into }, Outcome::UpToDate) => {
            Notification::info(tr("Already up to date")).body(trf(
                "'{0}' already has everything from '{1}'",
                &[into, name],
            ))
        }
        (Integration::Merge { name, into }, Outcome::FastForward) => {
            Notification::success(trf("Fast-forwarded '{0}' to '{1}'", &[into, name]))
        }
        (Integration::Merge { name, into }, _) => {
            Notification::success(trf("Merged '{0}' into '{1}'", &[name, into]))
        }
        (Integration::Rebase { branch, onto }, Outcome::UpToDate) => {
            Notification::info(tr("Already up to date"))
                .body(trf("'{0}' is already based on '{1}'", &[branch, onto]))
        }
        (Integration::Rebase { branch, onto }, Outcome::FastForward) => {
            Notification::success(trf("Fast-forwarded '{0}' to '{1}'", &[branch, onto]))
        }
        (Integration::Rebase { branch, onto }, _) => {
            Notification::success(trf("Rebased '{0}' onto '{1}'", &[branch, onto]))
        }
    };
    let title = titled(
        workspace.git().read(cx),
        repo,
        notification.title.to_string(),
    );
    notify(
        workspace,
        Notification {
            title: title.into(),
            ..notification
        },
        cx,
    );
}
