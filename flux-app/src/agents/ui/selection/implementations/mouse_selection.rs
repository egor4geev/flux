//! Selecting with the mouse: the point under it, words, whole texts.

use flux_agent::EntryId;
use gpui::{
    AnyElement, App, DispatchPhase, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Styled, WeakEntity, Window, canvas,
};

use crate::agents::chat::ClaudeChat;
use crate::base::selection::{Selection, point_at, text_at, word_at};

// --- The mouse and the keys ---

/// The mouse down on a message's text: a selection starts there (a double click takes the word, a
/// triple one the whole paragraph, ⇧ extends the selection); the chat takes the keyboard for ⌘C.
pub fn mouse_down(
    chat: WeakEntity<ClaudeChat>,
    entry: EntryId,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        let started = chat
            .update(cx, |chat, cx| {
                let focus = chat.focus_handle.clone();
                let state = chat.shown_transcript_mut();
                let point = point_at(&state.drawn, entry, event.position)?;
                let (anchor, head) = match event.click_count {
                    2 => word_at(&state.drawn, entry, point),
                    count if count >= 3 => text_at(&state.drawn, entry, point),
                    _ => match state
                        .selection
                        .filter(|old| event.modifiers.shift && old.entry == entry)
                    {
                        Some(old) => (old.anchor, point),
                        None => (point, point),
                    },
                };
                state.selection = Some(Selection {
                    entry,
                    anchor,
                    head,
                    dragging: event.click_count <= 1,
                });
                window.focus(&focus);
                cx.notify();
                Some(())
            })
            .ok()
            .flatten();
        // Not to the chat's own mouse down (it clears the selection) nor to the card under it.
        if started.is_some() {
            cx.stop_propagation();
        }
    }
}

/// An invisible element of the conversation that follows the mouse while a selection is dragged —
/// over other messages and out of the list too — and ends it when the button goes up.
pub fn drag_listener(chat: WeakEntity<ClaudeChat>) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let moved = chat.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Bubble || event.pressed_button != Some(MouseButton::Left)
                {
                    return;
                }
                moved
                    .update(cx, |chat, cx| {
                        let state = chat.shown_transcript_mut();
                        let Some(selection) = state.selection.filter(|s| s.dragging) else {
                            return;
                        };
                        let point = point_at(&state.drawn, selection.entry, event.position);
                        if let Some(point) = point.filter(|&point| point != selection.head) {
                            state.selection = Some(Selection {
                                head: point,
                                ..selection
                            });
                            cx.notify();
                        }
                    })
                    .ok();
            });
            let released = chat.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                    return;
                }
                released
                    .update(cx, |chat, cx| {
                        let state = chat.shown_transcript_mut();
                        let Some(selection) = state.selection.filter(|s| s.dragging) else {
                            return;
                        };
                        // A click without a drag selects nothing.
                        state.selection = (!selection.is_empty()).then_some(Selection {
                            dragging: false,
                            ..selection
                        });
                        cx.notify();
                    })
                    .ok();
            });
        },
    )
    .absolute()
    .size_0()
    .into_any_element()
}
