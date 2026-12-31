//! The mouse over the breakpoints' place: what is pressed there is no press in the text.

use gpui::{
    Bounds, CursorStyle, DispatchPhase, Entity, Hitbox, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Window, point, size,
};

use crate::Editor;
use crate::api::BreakpointEvent;

/// Moved farther than this with the button down, the mouse is dragging, which does nothing here.
const DRAG: f64 = 4.;

pub(in crate::ui::breakpoints) fn listen(
    editor: &Entity<Editor>,
    slot: Hitbox,
    window: &mut Window,
) {
    window.set_cursor_style(CursorStyle::PointingHand, &slot);
    let pressed = editor.downgrade();
    let place = slot.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || !place.is_hovered(window) {
            return;
        }
        let taken = pressed.update(cx, |editor, cx| {
            window.focus(&editor.focus_handle);
            let Some(layout) = editor.layout.clone() else {
                return;
            };
            // Below the last line there is nothing to press.
            let Some(line) = layout.line_at_y(event.position.y) else {
                return;
            };
            match event.button {
                MouseButton::Left => editor.debug.pressed = Some((line, event.position)),
                MouseButton::Right => {
                    let top = point(place.bounds.left(), layout.line_top(line));
                    let bounds =
                        Bounds::new(top, size(place.bounds.size.width, layout.line_height));
                    cx.emit(BreakpointEvent::Menu { line, bounds });
                }
                _ => {}
            }
        });
        if taken.is_ok() && matches!(event.button, MouseButton::Left | MouseButton::Right) {
            window.prevent_default();
            cx.stop_propagation();
        }
    });
    let moved = editor.downgrade();
    let place = slot.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        let pointer = place.is_hovered(window).then_some(event.position.y);
        moved
            .update(cx, |editor, cx| {
                let dragged = |(_, from): (usize, _)| {
                    event.pressed_button != Some(MouseButton::Left)
                        || (event.position - from).magnitude() > DRAG
                };
                if editor.debug.pressed.is_some_and(dragged) {
                    editor.debug.pressed = None;
                }
                let line = |y| {
                    editor
                        .layout
                        .as_ref()
                        .and_then(|layout| layout.line_at_y(y))
                };
                let (was, is) = (editor.debug.pointer.map(line), pointer.map(line));
                editor.debug.pointer = pointer;
                if was != is {
                    cx.notify();
                }
            })
            .ok();
    });
    let released = editor.downgrade();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
            return;
        }
        let over = slot.is_hovered(window);
        released
            .update(cx, |editor, cx| {
                let Some((line, from)) = editor.debug.pressed.take() else {
                    return;
                };
                if over && (event.position - from).magnitude() <= DRAG {
                    let alt = event.modifiers.alt;
                    cx.emit(BreakpointEvent::Clicked { line, alt });
                }
            })
            .ok();
    });
}
