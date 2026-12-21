//! The keys of the conflicts dialog.

use gpui::{App, KeyBinding, actions};

actions!(
    conflicts_dialog,
    [
        SelectNext,
        SelectPrevious,
        ExtendNext,
        ExtendPrevious,
        MergeSelected,
        AcceptLeftColumn,
        AcceptRightColumn,
        Dismiss,
    ]
);

pub fn init(cx: &mut App) {
    let context = Some("ConflictsDialog");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, context),
            KeyBinding::new("up", SelectPrevious, context),
            KeyBinding::new("shift-down", ExtendNext, context),
            KeyBinding::new("shift-up", ExtendPrevious, context),
            KeyBinding::new("enter", MergeSelected, context),
            // The first letters of Accept Yours / Accept Theirs (the left and right columns).
            KeyBinding::new("alt-y", AcceptLeftColumn, context),
            KeyBinding::new("alt-t", AcceptRightColumn, context),
            KeyBinding::new("escape", Dismiss, context),
        ],
    );
}
