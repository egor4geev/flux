//! The keys of the dialog.

use gpui::{App, KeyBinding, actions};

actions!(go_to_line, [Toggle, Confirm, Dismiss]);

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-l", Toggle, Some("Workspace")),
            KeyBinding::new("enter", Confirm, Some("GoToLine")),
            KeyBinding::new("escape", Dismiss, Some("GoToLine")),
        ],
    );
}
