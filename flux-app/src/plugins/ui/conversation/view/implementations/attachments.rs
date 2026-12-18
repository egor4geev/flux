use flux_plugin::api::ui::{Message, MessagePart, RichSpan, RowAction};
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

/// The message offers the conversation's action (API 0.5): its own list names it, or it has none.
pub(in crate::plugins::ui::conversation::view) fn offers(
    message: &Message,
    action: &RowAction,
) -> bool {
    message
        .actions
        .as_ref()
        .is_none_or(|ids| ids.contains(&action.id))
}

/// A message's text for Copy Text: its text, quotes and code, a part a line.
pub(in crate::plugins::ui::conversation) fn message_text(message: &Message) -> String {
    let spans = |spans: &[RichSpan]| {
        spans
            .iter()
            .map(|span| span.text.as_str())
            .collect::<String>()
    };
    message
        .parts
        .iter()
        .filter_map(|part| match part {
            MessagePart::Text(text) | MessagePart::Quote(text) | MessagePart::Notice(text) => {
                Some(spans(text))
            }
            MessagePart::Code(code) => Some(code.text.clone()),
            MessagePart::Link(link) => Some(link.url.clone()),
            _ => None,
        })
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}
