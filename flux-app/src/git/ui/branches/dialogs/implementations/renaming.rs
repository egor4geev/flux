//! Renaming a branch.

use std::collections::HashSet;

use gpui::{Context, SharedString, Window};

use crate::base::input_dialog::InputDialog;
use crate::base::notifications::Notification;
use crate::git::ui::branches::dialogs::{notify, notify_error, titled};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

// --- Rename ---

/// What is wrong with a new name for `old`, if anything.
pub(crate) fn rename_error(
    name: &str,
    old: &str,
    existing: &HashSet<String>,
) -> Result<(), SharedString> {
    flux_git::check_branch_name(name)
        .map_err(|reason| SharedString::from(tr(reason).to_string()))?;
    if name == old {
        return Err(tr("Enter a new name").into());
    }
    if existing.contains(name) {
        return Err(trf("Branch '{0}' already exists", &[&name]).into());
    }
    Ok(())
}

pub(in crate::git::ui::branches::dialogs) fn rename(
    workspace: &mut Workspace,
    repo: usize,
    old: String,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let refs = workspace.git().read(cx).refs(repo);
    let has_upstream = refs
        .local(&old)
        .is_some_and(|branch| branch.upstream.is_some());
    let existing: HashSet<String> = refs
        .local
        .iter()
        .map(|branch| branch.name.clone())
        .collect();
    let weak = cx.weak_entity();
    workspace.toggle_dialog(window, cx, move |window, cx| {
        let title = trf("Rename '{0}'", &[&old]);
        let mut dialog = InputDialog::new(title, tr("New name"), window, cx)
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
                weak.update(cx, |workspace, cx| {
                    rename_branch(workspace, repo, old, new, unset, window, cx)
                })
                .ok();
            })
    });
}

fn rename_branch(
    workspace: &mut Workspace,
    repo: usize,
    old: String,
    new: String,
    unset_upstream: bool,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let task = workspace.git().update(cx, |git, cx| {
        git.rename_branch(repo, &old, &new, unset_upstream, cx)
    });
    cx.spawn_in(window, async move |this, cx| {
        let result = task.await;
        this.update(cx, |this, cx| match result {
            Ok(()) => {
                let title = titled(
                    this.git().read(cx),
                    repo,
                    trf("Renamed '{0}' to '{1}'", &[&old, &new]),
                );
                notify(this, Notification::success(title), cx)
            }
            Err(error) => notify_error(this, repo, tr("Rename failed"), &error, cx),
        })
        .ok();
    })
    .detach();
}
