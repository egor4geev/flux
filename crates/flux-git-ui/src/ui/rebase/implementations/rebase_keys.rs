//! The keys of the interactive rebase and of the message dialog.

use gpui::{App, KeyBinding, actions};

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
    flux_base::keymap::bind_keys(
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
            KeyBinding::new("alt-up", MoveUp, list),
            KeyBinding::new("alt-down", MoveDown, list),
            KeyBinding::new("alt-shift-up", MoveUp, list),
            KeyBinding::new("alt-shift-down", MoveDown, list),
            KeyBinding::new("tab", FocusMessage, list),
        ],
    );
    let dialog = Some("RebaseDialog");
    flux_base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-enter", Start, dialog),
            KeyBinding::new("escape", Dismiss, dialog),
        ],
    );
    let message = Some("CommitMessageDialog");
    flux_base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-enter", ConfirmMessage, message),
            KeyBinding::new("escape", DismissMessage, message),
        ],
    );
}
