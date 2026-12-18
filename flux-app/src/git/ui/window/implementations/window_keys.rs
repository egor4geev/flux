//! The keys of the Git window.

use gpui::{App, KeyBinding, actions};

actions!(
    git_window,
    [HideWindow, MoveToEditor, MoveToPanel, CloseTab]
);

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [KeyBinding::new(
            "shift-escape",
            HideWindow,
            Some("GitWindow"),
        )],
    );
}
