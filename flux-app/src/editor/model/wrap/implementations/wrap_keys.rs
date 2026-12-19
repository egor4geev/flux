//! The keys of soft wraps.

use gpui::{App, KeyBinding, actions};

actions!(
    editor,
    [
        /// ⌃⌥W: soft wraps on or off in this editor (JetBrains: View → Active Editor → Soft-Wrap).
        ToggleSoftWrap,
    ]
);

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [KeyBinding::new(
            "ctrl-alt-w",
            ToggleSoftWrap,
            Some("Editor"),
        )],
    );
}
