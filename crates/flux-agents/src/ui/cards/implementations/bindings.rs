use gpui::{App, KeyBinding, actions};

use crate::ui::cards::{PickRow, ROWS_CONTEXT};

actions!(
    claude_cards,
    [
        /// ↑ or ←: the answer before.
        SelectPrevious,
        /// ↓ or →: the answer after.
        SelectNext,
        /// ↵: the answer the keys are on; several picked answers go.
        Confirm,
        /// ⌘↵: the recommended answer.
        TakeRecommended,
        /// Esc: deny the call, decline the question, keep planning.
        Dismiss,
        /// Space: an answer of a question with several.
        Toggle,
    ]
);

pub fn init(cx: &mut App) {
    let rows = Some(ROWS_CONTEXT);
    let mut bindings = vec![
        KeyBinding::new("up", SelectPrevious, rows),
        KeyBinding::new("left", SelectPrevious, rows),
        KeyBinding::new("down", SelectNext, rows),
        KeyBinding::new("right", SelectNext, rows),
        KeyBinding::new("enter", Confirm, rows),
        KeyBinding::new("cmd-enter", TakeRecommended, rows),
        KeyBinding::new("escape", Dismiss, rows),
        KeyBinding::new("space", Toggle, rows),
    ];
    for n in 1..=9 {
        bindings.push(KeyBinding::new(&n.to_string(), PickRow(n - 1), rows));
    }
    flux_base::keymap::bind_keys(cx, bindings);
}
