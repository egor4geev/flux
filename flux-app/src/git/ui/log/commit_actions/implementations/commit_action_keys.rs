//! The keys of the operations on commits.

use gpui::{App, KeyBinding, actions};

actions!(reset_dialog, [Confirm, Dismiss, SelectNext, SelectPrevious]);

pub fn init(cx: &mut App) {
    let context = Some("ResetDialog");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Confirm, context),
            KeyBinding::new("escape", Dismiss, context),
            KeyBinding::new("down", SelectNext, context),
            KeyBinding::new("up", SelectPrevious, context),
        ],
    );
}
