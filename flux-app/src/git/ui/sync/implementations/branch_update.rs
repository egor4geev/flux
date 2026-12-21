//! Updating a branch that is not checked out.

use flux_git::{GitError, Outcome};
use gpui::{App, Entity, Window};

use crate::base::notifications::Notification;
use crate::git::GitStore;
use crate::git::model::sync::is_diverged;
use crate::git::ui::sync::update_project;
use crate::i18n::{tr, trf};

// --- Update of a branch ---

/// Update in the branches popup: the current branch — Update Project for its repository; another
/// one — moved forward to its upstream without a checkout.
pub fn update_branch(
    git: Entity<GitStore>,
    repo: usize,
    name: String,
    open_update_dialog: impl FnOnce(Vec<usize>, &mut Window, &mut App),
    window: &mut Window,
    cx: &mut App,
) {
    if git.read(cx).current_branch(repo).as_deref() == Some(name.as_str()) {
        return update_project(git, Some(vec![repo]), open_update_dialog, window, cx);
    }
    let upstream = git
        .read(cx)
        .refs(repo)
        .local(&name)
        .and_then(|branch| branch.upstream.clone());
    let task = git.update(cx, |git, cx| git.fast_forward(repo, &name, cx));
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            git.update(cx, |git, cx| {
                let notification = match &result {
                    Ok(Outcome::UpToDate) => Notification::info(trf("{0} is up to date", &[&name])),
                    Ok(_) => {
                        let mut notification = Notification::success(trf("Updated {0}", &[&name]));
                        if let Some(upstream) = &upstream {
                            notification =
                                notification.body(trf("Fast-forwarded to {0}", &[upstream]));
                        }
                        notification
                    }
                    Err(GitError::NoUpstream(_)) => {
                        Notification::warning(trf("No tracked branch for {0}", &[&name]))
                            .transient()
                    }
                    Err(err) if is_diverged(err) => Notification::warning(trf(
                        "Can't update {0}",
                        &[&name],
                    ))
                    .body(tr(
                        "It has commits of its own: check it out and update it (merge or rebase)",
                    )),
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
