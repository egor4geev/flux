//! The dialog's keys.

use gpui::{App, KeyBinding, actions};

actions!(input_dialog, [Confirm, Dismiss]);

pub fn init(cx: &mut App) {
    let context = Some("InputDialog");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Confirm, context),
            KeyBinding::new("escape", Dismiss, context),
        ],
    );
}
