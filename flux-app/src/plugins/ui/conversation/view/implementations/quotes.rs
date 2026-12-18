use flux_plugin::api::ui::MessageQuote;
use gpui::prelude::*;
use gpui::{FontWeight, Hsla, SharedString, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};

/// A quote: the author in their color, one line of the text, a bar on the left.
pub(in crate::plugins::ui::conversation::view) fn quote_block(
    quote: &MessageQuote,
    color: Hsla,
    ui: UiColors,
) -> gpui::Div {
    quote_lines(quote.author.clone().into(), &quote.text, color, ui)
}

/// A title in `color` over one line of text, a bar on the left: a quote, the message being
/// edited.
pub(in crate::plugins::ui::conversation::view) fn quote_lines(
    title: SharedString,
    text: &str,
    color: Hsla,
    ui: UiColors,
) -> gpui::Div {
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .px(px(8.))
        .pt(px(3.))
        .pb(px(4.))
        .rounded(px(ui::RADIUS_XS))
        .border_l_2()
        .border_color(color)
        .bg(UiColors::tint(color, 0.08))
        .text_size(px(theme::TEXT_SM))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color)
                .truncate()
                // Reserve the title line's height even while a reply target is still being fetched.
                .child(if title.is_empty() {
                    SharedString::from("\u{00A0}")
                } else {
                    title
                }),
        )
        .child(
            div()
                .text_color(ui.text_muted)
                .truncate()
                .child(text.replace('\n', " ")),
        )
}

/// The bar over the field: an icon, what it is about (a quote, the message being edited), ×.
pub(in crate::plugins::ui::conversation::view) fn field_bar(
    glyph: IconName,
    block: gpui::Div,
    close: gpui::Stateful<gpui::Div>,
    ui: UiColors,
) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(9.))
        .px(px(4.))
        .pb(px(6.))
        .border_b_1()
        .border_color(ui.divider)
        .child(icon(glyph, ui.accent_text))
        .child(block.flex_1().min_w_0())
        .child(close)
}
