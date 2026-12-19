//! The keys of the hover popup.

use gpui::prelude::*;
use gpui::{App, Context, Div, KeyBinding, ModifiersChangedEvent, actions};

use crate::editor::Editor;
use crate::editor::ui::hover::{open_link_at_caret, show_at_cursor, update_link};

actions!(editor, [ShowHover, OpenLinkAtCaret]);

actions!(hover, [HideHover]);

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("f1", ShowHover, Some("Editor")),
            KeyBinding::new("escape", HideHover, Some("Editor && showing_hover")),
        ],
    );
}

/// Registers the editor actions: F1 always, hiding only while there is a popup. Also follows ⌘
/// for the link under the mouse.
pub fn actions(root: Div, editor: &Editor, cx: &mut Context<Editor>) -> Div {
    root.on_modifiers_changed(cx.listener(|editor, event: &ModifiersChangedEvent, _, cx| {
        update_link(editor, event.modifiers, cx)
    }))
    .on_action(cx.listener(|editor, _: &ShowHover, _, cx| show_at_cursor(editor, cx)))
    .on_action(
        cx.listener(|editor, _: &OpenLinkAtCaret, window, cx| {
            open_link_at_caret(editor, window, cx)
        }),
    )
    .when(editor.hover.popup.is_some(), |root| {
        root.on_action(cx.listener(|editor, _: &HideHover, _, cx| {
            if editor.hover.popup.take().is_some() {
                cx.notify();
            } else {
                cx.propagate();
            }
        }))
    })
}
