//! The picker's keys.

use gpui::{App, KeyBinding, actions};

actions!(
    picker,
    [
        SelectNext,
        SelectPrevious,
        SelectNextPage,
        SelectPreviousPage,
        Confirm,
        Dismiss,
        /// The selected row removed, if the list can do it ([`PickerDelegate::delete`]): ⌘⌫ in the
        /// history of Claude's sessions (part 10.2); lists bind it in their own key context.
        DeleteSelected,
    ]
);

pub fn init(cx: &mut App) {
    let context = Some("Picker");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, context),
            KeyBinding::new("up", SelectPrevious, context),
            KeyBinding::new("ctrl-n", SelectNext, context),
            KeyBinding::new("ctrl-p", SelectPrevious, context),
            KeyBinding::new("pagedown", SelectNextPage, context),
            KeyBinding::new("pageup", SelectPreviousPage, context),
            KeyBinding::new("enter", Confirm, context),
            KeyBinding::new("escape", Dismiss, context),
        ],
    );
}
