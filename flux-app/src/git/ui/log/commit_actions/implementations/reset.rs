//! Resetting the branch to a commit: the modes and the dialog.

use flux_git::ResetMode;
use gpui::{Context, Window};

use crate::git::ui::log::commit_actions::ResetDialog;
use crate::i18n::tr;
use crate::workspace::Workspace;

// --- Reset ---

pub(in crate::git::ui::log::commit_actions) const RESET_MODES: [ResetMode; 4] = [
    ResetMode::Soft,
    ResetMode::Mixed,
    ResetMode::Hard,
    ResetMode::Keep,
];

pub(in crate::git::ui::log::commit_actions) fn mode_label(mode: ResetMode) -> &'static str {
    match mode {
        ResetMode::Soft => tr("Soft"),
        ResetMode::Mixed => tr("Mixed"),
        ResetMode::Hard => tr("Hard"),
        ResetMode::Keep => tr("Keep"),
    }
}

pub(in crate::git::ui::log::commit_actions) fn mode_note(mode: ResetMode) -> &'static str {
    match mode {
        ResetMode::Soft => {
            tr("Files aren't touched; the changes of the dropped commits stay staged.")
        }
        ResetMode::Mixed => {
            tr("Files aren't touched; the changes of the dropped commits stay, unstaged.")
        }
        ResetMode::Hard => tr(
            "Files become as in the commit: local changes and the dropped commits' changes are lost.",
        ),
        ResetMode::Keep => tr(
            "Files change as in the commit; local changes are kept, or the reset refuses if they are in the way.",
        ),
    }
}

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
