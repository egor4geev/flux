//! The keys of the push dialog.

use gpui::{App, KeyBinding, actions};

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
