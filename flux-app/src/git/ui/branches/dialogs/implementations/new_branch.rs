//! New Branch: creating a branch (checking its name and the most common prefixes are in
//! `model::branches::dialogs`).

use gpui::{Context, Window};

use crate::base::notifications::Notification;
use crate::git::model::branches::dialogs::in_the_way;
use crate::git::ui::branches::dialogs::{
    Done, NewBranchDialog, Then, notify, notify_error, run_checkout, titled,
};
use crate::git::{CheckoutMode, CheckoutTarget};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

// --- New Branch ---

/// The New Branch dialog: `start` is what the branch starts from, `name` a name to begin with.
pub(in crate::git::ui::branches::dialogs) fn new_branch(
    workspace: &mut Workspace,
    repo: usize,
    start: String,
    name: Option<String>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().clone();
    if git.read(cx).repos().get(repo).is_none() {
        return workspace.show_message(tr("No Git repository").into(), cx);
    }
    // From a remote branch, the local branch of the same name is the usual choice.
    let initial = name.unwrap_or_else(|| {
        let refs = git.read(cx).refs(repo);
        match refs.remote(&start) {
            Some(remote) => remote.short_name().to_string(),
            None => String::new(),
        }
    });
    let weak = cx.weak_entity();
    workspace.toggle_dialog(window, cx, move |window, cx| {
        NewBranchDialog::new(weak, git, repo, start, &initial, window, cx)
    });
}

/// Creates a branch; one that can't be checked out because of local changes is created, then
/// checked out the smart way (the question).
#[allow(clippy::too_many_arguments)]
pub(in crate::git::ui::branches::dialogs) fn create_branch(
    workspace: &mut Workspace,
    repo: usize,
    name: String,
    start: String,
    checkout: bool,
    overwrite: bool,
    done: Done,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let task = workspace.git().update(cx, |git, cx| {
        git.create_branch(repo, &name, &start, checkout, overwrite, cx)
    });
    cx.spawn_in(window, async move |this, cx| {
        let result = task.await;
        this.update_in(cx, |this, window, cx| match result {
            Ok(()) => {
                let title = if checkout {
                    trf("Checked out new branch '{0}' from '{1}'", &[&name, &start])
                } else {
                    trf("Created branch '{0}' from '{1}'", &[&name, &start])
                };
                let title = titled(this.git().read(cx), repo, title);
                notify(this, Notification::success(title), cx);
                done.finish(Ok(()));
            }
            Err(error) => match in_the_way(&error, &name) {
                // Nobody is at the computer: `checkout -b` changed nothing, and nothing is asked.
                Some(why) if done.quiet && checkout => done.finish(Err(why)),
                _ if checkout
                    && flux_git::blocked_by(&error)
                        .is_some_and(|blocked| !blocked.local.is_empty()) =>
                {
                    create_then_checkout(this, repo, name, start, overwrite, done, window, cx)
                }
                _ => {
                    notify_error(this, repo, tr("Branch not created"), &error, cx);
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
    workspace: &mut Workspace,
    repo: usize,
    name: String,
    start: String,
    overwrite: bool,
    done: Done,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let task = workspace.git().update(cx, |git, cx| {
        git.create_branch(repo, &name, &start, false, overwrite, cx)
    });
    cx.spawn_in(window, async move |this, cx| {
        let result = task.await;
        this.update_in(cx, |this, window, cx| match result {
            Ok(()) => run_checkout(
                this,
                repo,
                CheckoutTarget::Local(name),
                CheckoutMode::Normal,
                Then::Report,
                done,
                window,
                cx,
            ),
            Err(error) => {
                notify_error(this, repo, tr("Branch not created"), &error, cx);
                done.finish(Err(error.to_string()));
            }
        })
        .ok();
    })
    .detach();
}
