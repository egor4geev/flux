//! The keys of the interactive rebase and of the message dialog, the window-level actions.

use gpui::prelude::*;
use gpui::{App, Context, Div, KeyBinding, actions};

use crate::git;
use crate::git::ui::rebase::{drop_commits, edit_message, meld, open_interactive};
use crate::workspace::Workspace;

actions!(
    rebase_dialog,
    [
        SelectNext,
        SelectPrevious,
        ExtendNext,
        ExtendPrevious,
        Pick,
        Edit,
        Reword,
        Squash,
        Fixup,
        Drop,
        MoveUp,
        MoveDown,
        FocusMessage,
        Start,
        Dismiss,
    ]
);

// The message dialog (Edit Commit Message…, Squash Into…).
actions!(commit_message_dialog, [ConfirmMessage, DismissMessage]);

pub fn init(cx: &mut App) {
    let list = Some("RebaseList");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, list),
            KeyBinding::new("up", SelectPrevious, list),
            KeyBinding::new("shift-down", ExtendNext, list),
            KeyBinding::new("shift-up", ExtendPrevious, list),
            KeyBinding::new("p", Pick, list),
            KeyBinding::new("e", Edit, list),
            KeyBinding::new("r", Reword, list),
            KeyBinding::new("s", Squash, list),
            KeyBinding::new("f", Fixup, list),
            KeyBinding::new("d", Drop, list),
            KeyBinding::new("backspace", Drop, list),
            KeyBinding::new("delete", Drop, list),
            KeyBinding::new("alt-shift-up", MoveUp, list),
            KeyBinding::new("alt-shift-down", MoveDown, list),
            KeyBinding::new("tab", FocusMessage, list),
        ],
    );
    let dialog = Some("RebaseDialog");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-enter", Start, dialog),
            KeyBinding::new("escape", Dismiss, dialog),
        ],
    );
    let message = Some("CommitMessageDialog");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-enter", ConfirmMessage, message),
            KeyBinding::new("escape", DismissMessage, message),
        ],
    );
}

/// The window-level actions: `InteractiveRebase`, `EditCommitMessage`, `MeldCommits`,
/// `DropCommits`.
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(
        cx.listener(|this, action: &git::InteractiveRebase, window, cx| {
            open_interactive(this, action.repo, action.oid.clone(), window, cx)
        }),
    )
    .on_action(
        cx.listener(|this, action: &git::EditCommitMessage, window, cx| {
            edit_message(this, action.repo, action.oid.clone(), window, cx)
        }),
    )
    .on_action(cx.listener(|this, action: &git::MeldCommits, window, cx| {
        meld(this, action.clone(), window, cx)
    }))
    .on_action(cx.listener(|this, action: &git::DropCommits, window, cx| {
        drop_commits(this, action.repo, action.oids.clone(), window, cx)
    }))
}
