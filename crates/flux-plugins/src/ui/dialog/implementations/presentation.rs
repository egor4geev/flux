use gpui::{App, KeyBinding, actions};

use crate::view::{FocusNextField, FocusPreviousField};

actions!(
    plugin_dialog,
    [
        /// Esc, ×: the dialog closes.
        Dismiss,
    ]
);

pub(in crate::ui::dialog) const CONTEXT: &str = "PluginDialog";

pub fn init(cx: &mut App) {
    let context = Some(CONTEXT);
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("escape", Dismiss, context),
            // With the dialog itself focused (a view without fields): its first field, its last.
            KeyBinding::new("tab", FocusNextField, context),
            KeyBinding::new("shift-tab", FocusPreviousField, context),
        ],
    );
}
