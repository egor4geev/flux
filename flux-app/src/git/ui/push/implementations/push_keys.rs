//! The keys of the push dialog, and opening it.

use gpui::{App, Context, KeyBinding, Window, actions};

use crate::git::GitEvent;
use crate::git::ui::push::PushDialog;
use crate::i18n::tr;
use crate::workspace::Workspace;

actions!(
    push_dialog,
    [Confirm, Dismiss, SelectNext, SelectPrevious, ConfirmTarget]
);

pub fn init(cx: &mut App) {
    let dialog = Some("PushDialog");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Confirm, dialog),
            KeyBinding::new("cmd-enter", Confirm, dialog),
            KeyBinding::new("escape", Dismiss, dialog),
            KeyBinding::new("down", SelectNext, dialog),
            KeyBinding::new("up", SelectPrevious, dialog),
            // In the target branch field, ↵ only confirms the name.
            KeyBinding::new("enter", ConfirmTarget, Some("PushTarget")),
        ],
    );
}

/// Opens the dialog for the repositories of the window (or closes it, when open).
pub fn open(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let git = workspace.git().clone();
    if git.read(cx).repos().is_empty() {
        let message = tr("No Git repository");
        return git.update(cx, |git, cx| {
            git.report(GitEvent::Message(message.into()), cx)
        });
    }
    workspace.toggle_dialog(window, cx, move |window, cx| {
        PushDialog::new(git, None, window, cx)
    });
}

/// Push… of a chosen local branch of a repository (the branches popup): the dialog for that
/// repository only, with `branch` — its upstream or a branch of the same name as the target.
pub fn open_for_branch(
    workspace: &mut Workspace,
    repo: usize,
    branch: String,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().clone();
    if git.read(cx).repos().get(repo).is_none() {
        return;
    }
    workspace.toggle_dialog(window, cx, move |window, cx| {
        PushDialog::new(git, Some((repo, branch)), window, cx)
    });
}
