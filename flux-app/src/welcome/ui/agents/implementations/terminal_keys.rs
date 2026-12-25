use std::sync::Once;

use gpui::{App, KeyBinding, NoAction};

use crate::welcome::ui::guide::CONTEXT;

/// The keys the guide takes for itself (→ ← ↵ Esc Tab) go to the inline terminal while it has focus.
pub(in crate::welcome::ui::agents) fn bind_keys(cx: &mut App) {
    static BOUND: Once = Once::new();
    BOUND.call_once(|| {
        let terminal = format!("{CONTEXT} > Terminal");
        crate::base::keymap::bind_keys(
            cx,
            ["enter", "left", "right", "escape", "tab", "shift-tab"]
                .map(|key| KeyBinding::new(key, NoAction, Some(terminal.as_str()))),
        );
    });
}
