use gpui::{App, KeyBinding, actions};

use crate::agents::ui::cards::{PickRow, ROWS_CONTEXT};

actions!(
    claude_cards,
    [
        /// ↑: the row above.
        SelectPrevious,
        /// ↓: the row below.
        SelectNext,
        /// ↵ (⌘↵ on an edit): the highlighted row.
        Confirm,
        /// Esc: deny the call, decline the question, keep planning.
        Dismiss,
        /// Space: a checkbox of a question with several answers.
        Toggle,
        /// ↵ in a card's text field: deny with it, keep planning with it, answer "Other".
        SubmitField,
        /// Esc in a card's text field: back to the rows.
        CloseField,
    ]
);

/// A text field of a card.
pub(in crate::agents::ui::cards) const FIELD_CONTEXT: &str = "ClaudeCardField";

pub fn init(cx: &mut App) {
    let rows = Some(ROWS_CONTEXT);
    let mut bindings = vec![
        KeyBinding::new("up", SelectPrevious, rows),
        KeyBinding::new("down", SelectNext, rows),
        KeyBinding::new("enter", Confirm, rows),
        KeyBinding::new("cmd-enter", Confirm, rows),
        KeyBinding::new("escape", Dismiss, rows),
        KeyBinding::new("space", Toggle, rows),
        KeyBinding::new("enter", SubmitField, Some(FIELD_CONTEXT)),
        KeyBinding::new("escape", CloseField, Some(FIELD_CONTEXT)),
    ];
    for n in 1..=9 {
        bindings.push(KeyBinding::new(&n.to_string(), PickRow(n - 1), rows));
    }
    crate::base::keymap::bind_keys(cx, bindings);
}
