//! The keys of the Git window.

use gpui::{App, KeyBinding, actions};

actions!(
    git_window,
    [HideWindow, MoveToEditor, MoveToPanel, CloseTab, Close]
);

pub fn init(cx: &mut App) {
    flux_base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("shift-escape", HideWindow, Some("GitWindow")),
            KeyBinding::new("escape", Close, Some("GitLogWindow")),
        ],
    );
}
