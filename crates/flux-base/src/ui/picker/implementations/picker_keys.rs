//! The picker's keys.

use gpui::{App, KeyBinding, actions};

actions!(
    picker,
    [
        SelectNext,
        SelectPrevious,
        SelectNextPage,
        SelectPreviousPage,
        SelectFirst,
        SelectLast,
        Confirm,
        Dismiss,
        /// The selected row removed, if the list can do it ([`PickerDelegate::delete`]): ⌘⌫ in the
        /// history of Claude's sessions (part 10.2); lists bind it in their own key context.
        DeleteSelected,
    ]
);

pub fn init(cx: &mut App) {
    let context = Some("Picker");
    crate::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, context),
            KeyBinding::new("up", SelectPrevious, context),
            KeyBinding::new("ctrl-n", SelectNext, context),
            KeyBinding::new("ctrl-p", SelectPrevious, context),
            KeyBinding::new("pagedown", SelectNextPage, context),
            KeyBinding::new("pageup", SelectPreviousPage, context),
            KeyBinding::new("enter", Confirm, context),
            KeyBinding::new("cmd-enter", Confirm, context),
            KeyBinding::new("home", SelectFirst, context),
            KeyBinding::new("end", SelectLast, context),
            // The query field has these keys too; there the list takes them (⌘← ⌘→ move the caret).
            KeyBinding::new("home", SelectFirst, Some("Picker > TextInput")),
            KeyBinding::new("end", SelectLast, Some("Picker > TextInput")),
            KeyBinding::new("escape", Dismiss, context),
        ],
    );
}
