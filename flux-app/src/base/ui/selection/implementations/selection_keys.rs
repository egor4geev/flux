//! The keys of a selection: copying, selecting all, the selected text.

use gpui::prelude::*;
use gpui::{
    App, ClipboardItem, Context, KeyBinding, KeyDownEvent, MouseButton, MouseDownEvent, actions,
};

use crate::agents::chat::ClaudeChat;
use crate::base::model::selection::selected_text;

actions!(
    claude_chat,
    [
        /// ⌘C: the selected text of a message.
        CopySelection,
        /// Esc: the selection goes (only then — otherwise Esc does what it did).
        ClearSelection,
    ]
);

pub fn init(cx: &mut App) {
    let context = Some("ClaudeChat");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-c", CopySelection, context),
            KeyBinding::new("escape", ClearSelection, context),
        ],
    );
}

/// The chat's handlers: ⌘C and Esc for the selection, a click elsewhere clears it, typing while
/// the conversation has the keyboard goes on in the message field.
pub fn actions(root: gpui::Div, cx: &mut Context<ClaudeChat>) -> gpui::Div {
    root.on_action(cx.listener(|chat, _: &CopySelection, _, cx| {
        let state = chat.shown_transcript();
        let text = state
            .selection
            .as_ref()
            .and_then(|selection| selected_text(&state.drawn, selection));
        match text {
            Some(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            None => cx.propagate(),
        }
    }))
    .on_action(cx.listener(|chat, _: &ClearSelection, _, cx| {
        if chat.shown_transcript_mut().selection.take().is_some() {
            cx.notify();
        } else {
            cx.propagate();
        }
    }))
    .on_mouse_down(
        MouseButton::Left,
        cx.listener(|chat, _: &MouseDownEvent, _, cx| {
            if chat.shown_transcript_mut().selection.take().is_some() {
                cx.notify();
            }
        }),
    )
    .on_key_down(cx.listener(|chat, event: &KeyDownEvent, window, cx| {
        let keys = &event.keystroke;
        let typed = keys
            .key_char
            .as_ref()
            .filter(|text| !text.is_empty() && !text.chars().any(char::is_control));
        let Some(typed) = typed.cloned() else {
            return;
        };
        if keys.modifiers.platform
            || keys.modifiers.control
            || keys.modifiers.function
            || !chat.agents.is_empty()
            || !chat.focus_handle.is_focused(window)
        {
            return;
        }
        chat.shown_transcript_mut().selection = None;
        chat.composer()
            .clone()
            .update(cx, |composer, cx| composer.type_text(&typed, window, cx));
        cx.stop_propagation();
        cx.notify();
    }))
}
