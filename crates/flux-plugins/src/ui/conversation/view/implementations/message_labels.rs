use flux_plugin::api::ui::{Delivery, Message, RichSpan};
use gpui::prelude::*;
use gpui::{AnyElement, div, px};

use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::i18n::tr;
use crate::model::conversation::view::{day_label, message_clock, short_count};

/// A day, a line of the chat's own.
const LABEL_SIZE: f32 = 11.5;

/// The time and the marks at a bubble's foot.
pub(in crate::ui::conversation::view) const META_SIZE: f32 = 11.;

/// A line of the chat's own ("Anna joined the group"): in the middle, quiet.
pub(in crate::ui::conversation::view) fn render_notice(
    spans: &[RichSpan],
    ui: UiColors,
) -> AnyElement {
    let text: String = spans.iter().map(|span| span.text.as_str()).collect();
    div()
        .w_full()
        .flex()
        .justify_center()
        .child(
            div()
                .min_w_0()
                .py(px(3.))
                .text_center()
                .text_size(px(LABEL_SIZE))
                .text_color(ui.text_muted)
                .child(text),
        )
        .into_any_element()
}

/// The time, "edited", a post's views and the delivery mark, at the right of a bubble's foot.
pub(in crate::ui::conversation::view) fn render_meta(
    message: &Message,
    ui: UiColors,
) -> AnyElement {
    let mark = message.delivery.and_then(|delivery| match delivery {
        Delivery::Sending => Some(icon(IconName::Clock, ui.text_muted)),
        Delivery::Sent => Some(icon(IconName::Check, ui.text_muted)),
        Delivery::Read => Some(icon(IconName::CheckAll, ui.accent_text)),
        // The line under it says so.
        Delivery::Failed => None,
    });
    // A channel's post signed by its author (part 5): the name before the views.
    let signature = message
        .views
        .and(message.author.as_ref())
        .filter(|author| author.avatar.is_none())
        .map(|author| author.name.clone());
    div()
        .flex_1()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(4.))
        .text_size(px(META_SIZE))
        .text_color(ui.text_muted)
        .whitespace_nowrap()
        .children(signature.map(|name| div().max_w(px(180.)).mr(px(4.)).truncate().child(name)))
        // A channel's post (part 5): the eye and how many have seen it.
        .when_some(message.views, |meta, views| {
            meta.child(icon(IconName::Eye, ui.text_muted).size(px(13.)))
                .child(short_count(views))
                .child("·")
        })
        .when(message.edited, |meta| meta.child(tr("edited")))
        .child(message_clock(message))
        .children(mark.map(|mark| mark.size(px(13.))))
        .into_any_element()
}

/// A day's line between days: "Today", "Yesterday", "17 November", with the year when not this
/// one.
pub(in crate::ui::conversation::view) fn day_divider(
    local: i64,
    now: i64,
    ui: UiColors,
) -> AnyElement {
    div()
        .w_full()
        .flex()
        .justify_center()
        .pt(px(4.))
        .pb(px(8.))
        .text_size(px(LABEL_SIZE))
        .text_color(ui.text_muted)
        .child(day_label(local, now))
        .into_any_element()
}

/// The "New messages" line.
pub(in crate::ui::conversation::view) fn unread_divider(column: f32, ui: UiColors) -> AnyElement {
    let line = || div().flex_1().h(px(1.)).bg(UiColors::tint(ui.accent, 0.3));
    div()
        .w(px(column))
        .flex()
        .items_center()
        .gap(px(12.))
        .pt(px(2.))
        .pb(px(6.))
        .text_size(px(LABEL_SIZE))
        .text_color(ui.accent_text)
        .child(line())
        .child(tr("New messages"))
        .child(line())
        .into_any_element()
}

/// Over an end of the feed while its messages are on the way.
pub(in crate::ui::conversation::view) fn loading_pill(ui: UiColors) -> gpui::Div {
    div().left_0().right_0().flex().justify_center().child(
        div()
            .px(px(10.))
            .py(px(2.))
            .rounded(px(10.))
            .bg(ui.elevated)
            .border_1()
            .border_color(ui.elevated_border)
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
            .child(tr("Loading…")),
    )
}
