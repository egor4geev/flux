//! The prompt's keys.

use gpui::{App, KeyBinding, actions};

actions!(
    prompt_input,
    [
        MoveLeft,
        MoveRight,
        SelectLeft,
        SelectRight,
        MoveWordLeft,
        MoveWordRight,
        SelectWordLeft,
        SelectWordRight,
        MoveUp,
        MoveDown,
        SelectUp,
        SelectDown,
        MoveLineStart,
        MoveLineEnd,
        SelectLineStart,
        SelectLineEnd,
        MoveToStart,
        MoveToEnd,
        SelectToStart,
        SelectToEnd,
        Backspace,
        Delete,
        DeleteWordBackward,
        DeleteToLineStart,
        /// ⇧↵, ⌥↵: a line break (↵ alone goes to the parent).
        InsertNewline,
        SelectAll,
        Copy,
        Cut,
        Paste,
        Undo,
        Redo,
        /// The parent's list for the text at the caret: ↓, ↑, ↵ or ⇥, Esc.
        MenuNext,
        MenuPrevious,
        MenuAccept,
        MenuDismiss,
    ]
);

pub(in crate::base::ui::prompt_input::field) const CONTEXT: &str = "PromptInput";

pub fn init(cx: &mut App) {
    let context = Some(CONTEXT);
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("left", MoveLeft, context),
            KeyBinding::new("right", MoveRight, context),
            KeyBinding::new("shift-left", SelectLeft, context),
            KeyBinding::new("shift-right", SelectRight, context),
            KeyBinding::new("alt-left", MoveWordLeft, context),
            KeyBinding::new("alt-right", MoveWordRight, context),
            KeyBinding::new("alt-shift-left", SelectWordLeft, context),
            KeyBinding::new("alt-shift-right", SelectWordRight, context),
            KeyBinding::new("up", MoveUp, context),
            KeyBinding::new("down", MoveDown, context),
            KeyBinding::new("shift-up", SelectUp, context),
            KeyBinding::new("shift-down", SelectDown, context),
            KeyBinding::new("cmd-left", MoveLineStart, context),
            KeyBinding::new("cmd-right", MoveLineEnd, context),
            KeyBinding::new("home", MoveLineStart, context),
            KeyBinding::new("end", MoveLineEnd, context),
            KeyBinding::new("cmd-shift-left", SelectLineStart, context),
            KeyBinding::new("cmd-shift-right", SelectLineEnd, context),
            KeyBinding::new("shift-home", SelectLineStart, context),
            KeyBinding::new("shift-end", SelectLineEnd, context),
            KeyBinding::new("cmd-up", MoveToStart, context),
            KeyBinding::new("cmd-down", MoveToEnd, context),
            KeyBinding::new("cmd-shift-up", SelectToStart, context),
            KeyBinding::new("cmd-shift-down", SelectToEnd, context),
            KeyBinding::new("backspace", Backspace, context),
            KeyBinding::new("shift-backspace", Backspace, context),
            KeyBinding::new("delete", Delete, context),
            KeyBinding::new("alt-backspace", DeleteWordBackward, context),
            KeyBinding::new("cmd-backspace", DeleteToLineStart, context),
            KeyBinding::new("shift-enter", InsertNewline, context),
            KeyBinding::new("alt-enter", InsertNewline, context),
            KeyBinding::new("cmd-a", SelectAll, context),
            KeyBinding::new("cmd-c", Copy, context),
            KeyBinding::new("cmd-x", Cut, context),
            KeyBinding::new("cmd-v", Paste, context),
            KeyBinding::new("cmd-z", Undo, context),
            KeyBinding::new("cmd-shift-z", Redo, context),
        ],
    );
    // After the field's own keys: with a list open, these win over ↑ ↓ above.
    let menu = Some("PromptInput && showing_menu");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", MenuNext, menu),
            KeyBinding::new("up", MenuPrevious, menu),
            KeyBinding::new("enter", MenuAccept, menu),
            KeyBinding::new("tab", MenuAccept, menu),
            KeyBinding::new("escape", MenuDismiss, menu),
        ],
    );
}
