//! The keys of the branch dialogs.

use gpui::{App, KeyBinding, actions};

actions!(
    new_branch_dialog,
    [Confirm, Dismiss, SelectNext, SelectPrevious]
);

pub fn init(cx: &mut App) {
    for context in ["NewBranchDialog", "MergeDialog", "RebaseOntoDialog"] {
        flux_base::keymap::bind_keys(
            cx,
            [
                KeyBinding::new("enter", Confirm, Some(context)),
                KeyBinding::new("escape", Dismiss, Some(context)),
            ],
        );
    }
    let merge = Some("MergeDialog");
    flux_base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, merge),
            KeyBinding::new("up", SelectPrevious, merge),
        ],
    );
}
