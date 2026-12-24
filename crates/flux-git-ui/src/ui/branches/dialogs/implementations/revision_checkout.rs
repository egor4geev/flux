//! Checkout Tag or Revision.

use flux_git::RefKind;
use gpui::{App, Context, Entity, Window};

use crate::ui::branches::dialogs::{
    Done, Then, checkout_ref, notify, notify_error, run_checkout, titled,
};
use crate::{CheckoutMode, CheckoutTarget, GitStore};
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_base::input_dialog::InputDialog;
use flux_base::notifications::Notification;

// --- Checkout Tag or Revision ---

/// Builds the "Checkout Tag or Revision" input dialog for `repo`.
pub fn checkout_revision_dialog(
    git: Entity<GitStore>,
    repo: usize,
    window: &mut Window,
    cx: &mut Context<InputDialog>,
) -> InputDialog {
    InputDialog::new(
        IconName::Tag,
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
        checkout_resolved(git, repo, revision, window, cx);
    })
}

/// Checks out a revision once git knows it: a local branch by name stays a branch, anything else
/// detaches HEAD.
fn checkout_resolved(
    git: Entity<GitStore>,
    repo: usize,
    revision: String,
    window: &mut Window,
    cx: &mut App,
) {
    let refs = git.read(cx).refs(repo);
    if refs.local(&revision).is_some() {
        return checkout_ref(git, repo, revision, RefKind::Local, window, cx);
    }
    if refs.remote(&revision).is_some() {
        return checkout_ref(git, repo, revision, RefKind::Remote, window, cx);
    }
    let task = git.update(cx, |git, cx| git.resolve_rev(repo, &revision, cx));
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            cx.update(|window, cx| match result {
                Ok(Some(oid)) => run_checkout(
                    git,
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
                        git.read(cx),
                        repo,
                        trf("Unknown revision '{0}'", &[&revision]),
                    );
                    notify(&git, Notification::error(title).transient(), cx)
                }
                Err(error) => notify_error(&git, repo, tr("Checkout failed"), &error, cx),
            })
            .ok();
        })
        .detach();
}
