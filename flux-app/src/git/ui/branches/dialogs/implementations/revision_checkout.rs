//! Checkout Tag or Revision.

use flux_git::RefKind;
use gpui::{Context, Window};

use crate::base::input_dialog::InputDialog;
use crate::base::notifications::Notification;
use crate::git::ui::branches::dialogs::{
    Done, Then, checkout_ref, current_repo, notify, notify_error, run_checkout, titled,
};
use crate::git::{CheckoutMode, CheckoutTarget};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

// --- Checkout Tag or Revision ---

pub(in crate::git::ui::branches::dialogs) fn checkout_revision(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(repo) = current_repo(workspace, cx) else {
        return;
    };
    let weak = cx.weak_entity();
    workspace.toggle_dialog(window, cx, move |window, cx| {
        InputDialog::new(
            tr("Checkout Tag or Revision"),
            tr("A tag, a branch or a commit hash"),
            window,
            cx,
        )
        .confirm_label(tr("Checkout"))
        .validate(
            |text, _, _| {
                if text.is_empty() {
                    Err(tr("Enter a revision").into())
                } else if text.chars().any(char::is_whitespace) {
                    Err(tr("A revision has no spaces").into())
                } else {
                    Ok(())
                }
            },
            cx,
        )
        .on_confirm(move |revision, _, window, cx| {
            weak.update(cx, |workspace, cx| {
                checkout_resolved(workspace, repo, revision, window, cx)
            })
            .ok();
        })
    });
}

/// Checks out a revision once git knows it: a local branch by name stays a branch, anything else
/// detaches HEAD.
fn checkout_resolved(
    workspace: &mut Workspace,
    repo: usize,
    revision: String,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let refs = workspace.git().read(cx).refs(repo);
    if refs.local(&revision).is_some() {
        return checkout_ref(workspace, repo, revision, RefKind::Local, window, cx);
    }
    if refs.remote(&revision).is_some() {
        return checkout_ref(workspace, repo, revision, RefKind::Remote, window, cx);
    }
    let task = workspace
        .git()
        .update(cx, |git, cx| git.resolve_rev(repo, &revision, cx));
    cx.spawn_in(window, async move |this, cx| {
        let result = task.await;
        this.update_in(cx, |this, window, cx| match result {
            Ok(Some(oid)) => run_checkout(
                this,
                repo,
                CheckoutTarget::Revision(revision),
                CheckoutMode::Normal,
                Then::Detached(oid),
                Done::none(),
                window,
                cx,
            ),
            Ok(None) => {
                let title = titled(
                    this.git().read(cx),
                    repo,
                    trf("Unknown revision '{0}'", &[&revision]),
                );
                notify(this, Notification::error(title).transient(), cx)
            }
            Err(error) => notify_error(this, repo, tr("Checkout failed"), &error, cx),
        })
        .ok();
    })
    .detach();
}
