//! The keys of the branch dialogs.

use gpui::{App, KeyBinding, actions};

actions!(new_branch_dialog, [Confirm, Dismiss]);

pub fn init(cx: &mut App) {
    let context = Some("NewBranchDialog");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Confirm, context),
            KeyBinding::new("escape", Dismiss, context),
        ],
    );
}
