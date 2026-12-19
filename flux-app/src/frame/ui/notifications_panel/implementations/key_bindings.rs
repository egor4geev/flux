use gpui::{App, KeyBinding, actions};

use crate::frame::ui::notifications_panel::CONTEXT;

actions!(
    notifications_panel,
    [
        /// Shows or hides the Notifications window (the launchpad, the bell, the palette).
        Toggle,
        /// ⇧Esc: hides the window.
        Hide,
        /// Esc: focus goes back to the editor, the window stays.
        FocusEditor,
        SelectNext,
        SelectPrevious,
        /// ↵: the first action of the selected notification.
        RunAction,
        /// ⌫: removes the selected notification from the journal.
        Remove,
        MarkAllAsRead,
        ClearAll,
        /// The gear: Settings.
        OpenSettings,
    ]
);

pub fn init(cx: &mut App) {
    let context = Some(CONTEXT);
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, context),
            KeyBinding::new("up", SelectPrevious, context),
            KeyBinding::new("enter", RunAction, context),
            KeyBinding::new("backspace", Remove, context),
            KeyBinding::new("delete", Remove, context),
            KeyBinding::new("escape", FocusEditor, context),
            KeyBinding::new("shift-escape", Hide, context),
        ],
    );
}
