//! Selecting with the mouse: the point under it, words, whole texts.

use flux_agent::EntryId;
use gpui::{
    AnyElement, App, Bounds, DispatchPhase, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Styled, TextLayout, WeakEntity, Window, canvas,
};

use crate::agents::chat::ClaudeChat;
use crate::base::model::selection::{Drawn, Point, Selection, text_at, word_at};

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

/// The point of the message `entry` nearest to `position`: in the text under it, else in the
/// nearest text (above the first — its start, below the last — its end). `None` while the
/// message isn't drawn.
pub fn point_at(drawn: &Drawn, entry: EntryId, position: gpui::Point<Pixels>) -> Option<Point> {
    let drawn = drawn.borrow();
    let texts = drawn.get(&entry)?;
    let laid: Vec<(usize, &TextLayout, Bounds<Pixels>)> = texts
        .texts
        .iter()
        .enumerate()
        .filter_map(|(index, text)| {
            let layout = text.layout.as_ref()?;
            Some((index, layout, layout.bounds()))
        })
        .collect();
    // The text whose rows hold the position, the nearest by its distance across; else the
    // nearest row of texts above or below.
    let distance_x = |bounds: &Bounds<Pixels>| {
        if position.x < bounds.left() {
            bounds.left() - position.x
        } else if position.x > bounds.right() {
            position.x - bounds.right()
        } else {
            Pixels::ZERO
        }
    };
    let distance_y = |bounds: &Bounds<Pixels>| {
        if position.y < bounds.top() {
            bounds.top() - position.y
        } else if position.y > bounds.bottom() {
            position.y - bounds.bottom()
        } else {
            Pixels::ZERO
        }
    };
    let (index, layout, bounds) = laid
        .iter()
        .min_by(|a, b| {
            (distance_y(&a.2), distance_x(&a.2))
                .partial_cmp(&(distance_y(&b.2), distance_x(&b.2)))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .copied()?;
    let len = texts.texts[index].text.len();
    // Beside a text in its rows: the nearest place of that row.
    let byte = if position.y >= bounds.top() && position.y <= bounds.bottom() {
        boundary_at(layout, &texts.texts[index].text, position)
    } else if position.y < bounds.top() {
        0
    } else {
        len
    };
    Some(Point {
        text: index,
        byte: byte.min(len),
    })
}

/// The position is in the rows of one of the message's texts, or beside them: a press there starts
/// a selection, one on a picture between the texts doesn't (a plugin's conversation).
pub fn in_text_rows(drawn: &Drawn, entry: EntryId, position: gpui::Point<Pixels>) -> bool {
    drawn.borrow().get(&entry).is_some_and(|texts| {
        texts
            .texts
            .iter()
            .filter_map(|text| text.layout.as_ref())
            .any(|layout| {
                let bounds = layout.bounds();
                position.y >= bounds.top() && position.y <= bounds.bottom()
            })
    })
}

/// The character boundary of `text` (drawn with `layout`) nearest to `position`: past the middle
/// of a character, after it (gpui gives the character under the position).
fn boundary_at(layout: &TextLayout, text: &str, position: gpui::Point<Pixels>) -> usize {
    let byte = match layout.index_for_position(position) {
        Ok(byte) => byte,
        Err(byte) => return byte.min(text.len()),
    };
    let byte = byte.min(text.len());
    let Some(c) = text[byte..].chars().next().filter(|&c| c != '\n') else {
        return byte;
    };
    let next = byte + c.len_utf8();
    match (
        layout.position_for_index(byte),
        layout.position_for_index(next),
    ) {
        // The next character on the same row: compare with the middle.
        (Some(left), Some(right)) if right.y == left.y && right.x > left.x => {
            if position.x > left.x + (right.x - left.x) / 2. {
                next
            } else {
                byte
            }
        }
        _ => byte,
    }
}
