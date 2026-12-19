//! Resetting the branch to a commit: the dialog (the modes are in `model::log::commit_actions`).

use flux_git::ResetMode;
use gpui::{Context, Window};

use crate::git::ui::log::commit_actions::ResetDialog;
use crate::i18n::tr;
use crate::workspace::Workspace;

// --- Reset ---

pub(in crate::git::ui::log::commit_actions) fn open_reset(
    workspace: &mut Workspace,
    repo: usize,
    oid: String,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().read(cx);
    if git.repos().get(repo).is_none() {
        return;
    }
    let branch = git
        .current_branch(repo)
        .unwrap_or_else(|| tr("HEAD").to_string());
    let weak = cx.weak_entity();
    workspace.toggle_dialog(window, cx, move |_, cx| ResetDialog {
        workspace: weak,
        repo,
        oid,
        branch,
        mode: ResetMode::Mixed,
        focus_handle: cx.focus_handle(),
    });
}
