//! The dialog's keys, with the ones of the frame it stands on.

use gpui::{App, KeyBinding, actions};

actions!(input_dialog, [Confirm, Dismiss]);

pub fn init(cx: &mut App) {
    crate::sheet::init(cx);
    let context = Some("InputDialog");
    crate::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Confirm, context),
            KeyBinding::new("cmd-enter", Confirm, context),
            KeyBinding::new("escape", Dismiss, context),
        ],
    );
}
