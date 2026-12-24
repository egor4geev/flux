//! New Branch: creating a branch (checking its name and the most common prefixes are in
//! `model::branches::dialogs`).

use gpui::{App, Entity, Window};

use crate::model::branches::dialogs::{in_the_way, revision_label};
use crate::ui::branches::dialogs::{Done, Then, notify, notify_error, run_checkout, titled};
use crate::{CheckoutMode, CheckoutTarget, GitStore};
use flux_base::i18n::{tr, trf};
use flux_base::notifications::Notification;

// --- New Branch ---

/// Suggested initial name for a new branch starting at `start`: from a remote branch, its local
/// short name; otherwise `name` or empty.
pub fn initial_branch_name(
    git: &GitStore,
    repo: usize,
    start: &str,
    name: Option<String>,
) -> String {
    name.unwrap_or_else(|| {
        let refs = git.refs(repo);
        match refs.remote(start) {
            Some(remote) => remote.short_name().to_string(),
            None => String::new(),
        }
    })
}

/// Creates a branch; one that can't be checked out because of local changes is created, then
/// checked out the smart way (the question).
#[allow(clippy::too_many_arguments)]
pub(in crate::ui::branches::dialogs) fn create_branch(
    git: Entity<GitStore>,
    repo: usize,
    name: String,
    start: String,
    checkout: bool,
    overwrite: bool,
    done: Done,
    window: &mut Window,
    cx: &mut App,
) {
    let task = git.update(cx, |git, cx| {
        git.create_branch(repo, &name, &start, checkout, overwrite, cx)
    });
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            cx.update(|window, cx| match result {
                Ok(()) => {
                    let start = revision_label(&start);
                    let title = if checkout {
                        trf("Checked out new branch '{0}' from '{1}'", &[&name, &start])
                    } else {
                        trf("Created branch '{0}' from '{1}'", &[&name, &start])
                    };
                    let title = titled(git.read(cx), repo, title);
                    notify(&git, Notification::success(title), cx);
                    done.finish(Ok(()));
                }
                Err(error) => match in_the_way(&error, &name) {
                    // Nobody is at the computer: `checkout -b` changed nothing, and nothing is asked.
                    Some(why) if done.quiet && checkout => done.finish(Err(why)),
                    _ if checkout
                        && flux_git::blocked_by(&error)
                            .is_some_and(|blocked| !blocked.local.is_empty()) =>
                    {
                        create_then_checkout(git, repo, name, start, overwrite, done, window, cx)
                    }
                    _ => {
                        notify_error(&git, repo, tr("Branch not created"), &error, cx);
                        done.finish(Err(error.to_string()));
                    }
                },
            })
            .ok();
        })
        .detach();
}

#[allow(clippy::too_many_arguments)]
fn create_then_checkout(
    git: Entity<GitStore>,
    repo: usize,
    name: String,
    start: String,
    overwrite: bool,
    done: Done,
    window: &mut Window,
    cx: &mut App,
) {
    let task = git.update(cx, |git, cx| {
        git.create_branch(repo, &name, &start, false, overwrite, cx)
    });
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            cx.update(|window, cx| match result {
                Ok(()) => run_checkout(
                    git,
                    repo,
                    CheckoutTarget::Local(name),
                    CheckoutMode::Normal,
                    Then::Report,
                    done,
                    window,
                    cx,
                ),
                Err(error) => {
                    notify_error(&git, repo, tr("Branch not created"), &error, cx);
                    done.finish(Err(error.to_string()));
                }
            })
            .ok();
        })
        .detach();
}
