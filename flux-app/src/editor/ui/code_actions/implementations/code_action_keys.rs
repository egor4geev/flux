//! The keys of code actions, the popup drawn and the window's actions.

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, KeyBinding, Window, actions};

use crate::editor::Editor;
use crate::editor::ui::code_actions::show;
use crate::workspace::Workspace;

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

/// The editor's handlers: none — ⌥↵ goes up to the window ([`workspace_actions`]), where the popup
/// lives and the edits of other files are applied.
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

/// The window's handlers: ⌥↵ from a focused editor.
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(
        cx.listener(|workspace, _: &ShowContextActions, window, cx| show(workspace, window, cx)),
    )
}
