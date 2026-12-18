//! Updating a branch that is not checked out.

use flux_git::{GitError, Outcome};
use gpui::{Context, Window};

use crate::base::notifications::Notification;
use crate::git;
use crate::git::ui::sync::update_project;
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

// --- Update of a branch ---

/// Update in the branches popup: the current branch — Update Project for its repository; another
/// one — moved forward to its upstream without a checkout.
pub(in crate::git::ui::sync) fn update_branch(
    workspace: &mut Workspace,
    action: &git::UpdateBranch,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().clone();
    if git.read(cx).current_branch(action.repo).as_deref() == Some(action.name.as_str()) {
        return update_project(workspace, Some(vec![action.repo]), window, cx);
    }
    let name = action.name.clone();
    let upstream = git
        .read(cx)
        .refs(action.repo)
        .local(&name)
        .and_then(|branch| branch.upstream.clone());
    let task = git.update(cx, |git, cx| git.fast_forward(action.repo, &name, cx));
    cx.spawn_in(window, async move |_, cx| {
        let result = task.await;
        git.update(cx, |git, cx| {
            let notification = match &result {
                Ok(Outcome::UpToDate) => Notification::info(trf("{0} is up to date", &[&name])),
                Ok(_) => {
                    let mut notification = Notification::success(trf("Updated {0}", &[&name]));
                    if let Some(upstream) = &upstream {
                        notification = notification.body(trf("Fast-forwarded to {0}", &[upstream]));
                    }
                    notification
                }
                Err(GitError::NoUpstream(_)) => {
                    Notification::warning(trf("No tracked branch for {0}", &[&name])).transient()
                }
                Err(err) if is_diverged(err) => {
                    Notification::warning(trf("Can't update {0}", &[&name])).body(tr(
                        "It has commits of its own: check it out and update it (merge or rebase)",
                    ))
                }
                Err(err) => {
                    return git.notify_error(&trf("Update of {0} failed", &[&name]), err, cx);
                }
            };
            git.notify(notification, cx);
        })
        .ok();
    })
    .detach();
}

/// git refused to move a branch because it has diverged ("non-fast-forward", "rejected").
fn is_diverged(error: &GitError) -> bool {
    let text = error.details().unwrap_or_default().to_lowercase();
    text.contains("non-fast-forward") || text.contains("[rejected]") || text.contains("diverged")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diverged_branches_are_told_apart() {
        let error = |message: &str| GitError::Failed {
            command: "git fetch".into(),
            message: message.into(),
        };
        assert!(is_diverged(&error(
            " ! [rejected]        main       -> main  (non-fast-forward)"
        )));
        assert!(!is_diverged(&error("fatal: couldn't find remote ref x")));
    }
}
