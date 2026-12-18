//! The keys of a selection: copying, selecting all, the selected text.

use gpui::prelude::*;
use gpui::{
    App, ClipboardItem, Context, KeyBinding, KeyDownEvent, MouseButton, MouseDownEvent, actions,
};

use crate::agents::chat::ClaudeChat;
use crate::base::api::Joint;
use crate::base::ui::selection::{Drawn, Part, Selection, range_in};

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

/// The selected text of the message, as it would be copied: texts joined by their joints, list
/// items with their markers when taken from their start.
pub fn selected_text(drawn: &Drawn, selection: &Selection) -> Option<String> {
    if selection.is_empty() {
        return None;
    }
    let drawn = drawn.borrow();
    let texts = drawn.get(&selection.entry)?;
    let (start, end) = selection.range();
    let parts: Vec<Part> = texts
        .texts
        .iter()
        .enumerate()
        .map(|(index, text)| Part {
            text: &text.text,
            joint: text.joint,
            marker: text.marker.as_ref().map(|marker| marker.as_ref()),
            range: range_in(start, end, index, text.text.len()),
        })
        .collect();
    let copied = join(&parts, start.text != end.text);
    (!copied.is_empty()).then_some(copied)
}

/// The selected stretches of `parts` joined; `several` — the selection spans texts, so list
/// items taken whole keep their markers.
fn join(parts: &[Part], several: bool) -> String {
    let mut out = String::new();
    let mut first = true;
    for part in parts {
        let Some(range) = part.range.clone() else {
            continue;
        };
        if !first {
            out.push_str(match part.joint {
                Joint::Block => "\n\n",
                Joint::Line => "\n",
                Joint::Cell => "\t",
            });
        }
        first = false;
        if let Some(marker) = part.marker.filter(|_| several && range.start == 0) {
            out.push_str(marker);
            out.push(' ');
        }
        out.push_str(&part.text[range]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_join_blocks_lines_and_cells() {
        let part = |text, joint, marker, range| Part {
            text,
            joint,
            marker,
            range,
        };
        let parts = [
            part("Intro text", Joint::Block, None, Some(6..10)),
            part("first", Joint::Block, Some("•"), Some(0..5)),
            part("second", Joint::Line, Some("•"), Some(0..6)),
            part("a", Joint::Block, None, Some(0..1)),
            part("b", Joint::Cell, None, Some(0..1)),
            part("c", Joint::Line, None, Some(0..1)),
            part("tail", Joint::Block, None, None),
        ];
        assert_eq!(join(&parts, true), "text\n\n• first\n• second\n\na\tb\nc");
        // Within one item: no marker.
        let one = [part("second", Joint::Line, Some("•"), Some(0..3))];
        assert_eq!(join(&one, false), "sec");
    }
}
