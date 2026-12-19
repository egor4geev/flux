use gpui::prelude::*;
use gpui::{
    AnyElement, DispatchPhase, MouseButton, MouseMoveEvent, MouseUpEvent, WeakEntity, canvas,
};

use crate::plugins::ui::conversation::view::Conversation;

/// An invisible element of the feed that follows the mouse while a selection is dragged — over
/// other messages and out of the feed too — and ends it when the button goes up. Painted after
/// the messages, it hears the button go up before their links do: a drag that ends on a link
/// doesn't open it.
pub(in crate::plugins::ui::conversation::view) fn drag_listener(
    conversation: WeakEntity<Conversation>,
) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let moved = conversation.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Bubble || event.pressed_button != Some(MouseButton::Left)
                {
                    return;
                }
                moved
                    .update(cx, |this, cx| this.drag_selection(event.position, cx))
                    .ok();
            });
            let released = conversation.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                    return;
                }
                released.update(cx, |this, cx| this.end_selection(cx)).ok();
            });
        },
    )
    .absolute()
    .size_0()
    .into_any_element()
}
