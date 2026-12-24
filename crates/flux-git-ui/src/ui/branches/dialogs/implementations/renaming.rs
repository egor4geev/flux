//! Renaming a branch.

use std::collections::HashSet;

use gpui::{App, Context, Entity, Window};

use crate::GitStore;
use crate::model::branches::dialogs::rename_error;
use crate::ui::branches::dialogs::{notify, notify_error, titled};
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_base::input_dialog::InputDialog;
use flux_base::notifications::Notification;

// --- Rename ---

/// Builds the "Rename" input dialog for branch `old`.
pub fn rename_dialog(
    git: Entity<GitStore>,
    repo: usize,
    old: String,
    window: &mut Window,
    cx: &mut Context<InputDialog>,
) -> InputDialog {
    let refs = git.read(cx).refs(repo);
    let has_upstream = refs
        .local(&old)
        .is_some_and(|branch| branch.upstream.is_some());
    let existing: HashSet<String> = refs
        .local
        .iter()
        .map(|branch| branch.name.clone())
        .collect();
    let title = trf("Rename '{0}'", &[&old]);
    let mut dialog = InputDialog::new(IconName::Pencil, title, tr("New name"), window, cx)
        .text(&old, cx)
        .confirm_label(tr("Rename"));
    if has_upstream {
        dialog = dialog.checkbox(tr("Unset upstream branch"), false);
    }
    let validate_old = old.clone();
    dialog
        .validate(
            move |name, _, _| rename_error(name, &validate_old, &existing),
            cx,
        )
        .on_confirm(move |new, values, window, cx| {
            let unset = values.first().copied().unwrap_or(false);
            rename_branch(git, repo, old, new, unset, window, cx);
        })
}

fn rename_branch(
    git: Entity<GitStore>,
    repo: usize,
    old: String,
    new: String,
    unset_upstream: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let task = git.update(cx, |git, cx| {
        git.rename_branch(repo, &old, &new, unset_upstream, cx)
    });
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            cx.update(|_, cx| match result {
                Ok(()) => {
                    let title = titled(
                        git.read(cx),
                        repo,
                        trf("Renamed '{0}' to '{1}'", &[&old, &new]),
                    );
                    notify(&git, Notification::success(title), cx)
                }
                Err(error) => notify_error(&git, repo, tr("Rename failed"), &error, cx),
            })
            .ok();
        })
        .detach();
}
