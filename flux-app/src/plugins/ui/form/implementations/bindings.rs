use gpui::{App, KeyBinding, actions};

use crate::plugins::ui::form::FormKeys;

actions!(
    plugin_form,
    [
        Confirm,
        Dismiss,
        FocusNext,
        FocusPrevious,
        /// Space on a focused checkbox.
        ToggleFocused,
        /// Space, ↓ or ↑ on a focused dropdown.
        OpenChoice,
        /// ↵ in a field of several lines in the interface's font: a new line.
        NewLine,
    ]
);

pub(in crate::plugins::ui::form) fn bind_keys(cx: &mut App) {
    if cx.has_global::<FormKeys>() {
        return;
    }
    cx.set_global(FormKeys);
    let form = Some("PluginForm");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Confirm, form),
            KeyBinding::new("cmd-enter", Confirm, form),
            KeyBinding::new("escape", Dismiss, form),
            KeyBinding::new("tab", FocusNext, form),
            KeyBinding::new("shift-tab", FocusPrevious, form),
        ],
    );
    let toggle = Some("PluginFormToggle");
    crate::base::keymap::bind_keys(cx, [KeyBinding::new("space", ToggleFocused, toggle)]);
    let choice = Some("PluginFormChoice");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("space", OpenChoice, choice),
            KeyBinding::new("down", OpenChoice, choice),
            KeyBinding::new("up", OpenChoice, choice),
        ],
    );
    crate::base::keymap::bind_keys(
        cx,
        [KeyBinding::new("enter", NewLine, Some("PluginFormLines"))],
    );
}
