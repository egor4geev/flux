//! The keys of code actions and the editor's placeholder hooks.

use gpui::{AnyElement, App, Context, Div, KeyBinding, Window, actions};

use crate::editor::Editor;

actions!(
    code_actions,
    [
        /// ⌥↵: the context actions at the caret.
        ShowContextActions,
    ]
);

// The popup's keys (context "ContextActions").
actions!(
    context_actions,
    [SelectNext, SelectPrevious, Confirm, Dismiss]
);

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [KeyBinding::new(
            "alt-enter",
            ShowContextActions,
            Some("Editor"),
        )],
    );
    let popup = Some("ContextActions");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, popup),
            KeyBinding::new("up", SelectPrevious, popup),
            KeyBinding::new("ctrl-n", SelectNext, popup),
            KeyBinding::new("ctrl-p", SelectPrevious, popup),
            KeyBinding::new("enter", Confirm, popup),
            KeyBinding::new("escape", Dismiss, popup),
        ],
    );
}

/// The editor's handlers: none — ⌥↵ goes up to the window (`workspace::lsp_edits`), where the
/// popup lives and the edits of other files are applied.
pub fn actions(root: Div, _editor: &Editor, _cx: &mut Context<Editor>) -> Div {
    root
}

/// The popup is the window's (a modal popup at the caret), not the editor's.
pub fn render(
    _editor: &Editor,
    _window: &mut Window,
    _cx: &mut Context<Editor>,
) -> Option<AnyElement> {
    None
}
