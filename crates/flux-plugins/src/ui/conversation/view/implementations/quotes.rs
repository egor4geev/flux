use flux_plugin::api::ui::MessageQuote;
use gpui::prelude::*;
use gpui::{FontWeight, SharedString, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};

/// A quote in a bubble: the author over one line of the text, a bar on the left.
pub(in crate::ui::conversation::view) fn quote_block(
    quote: &MessageQuote,
    ui: UiColors,
) -> gpui::Div {
    quote_lines(quote.author.clone().into(), &quote.text, ui)
        .w_full()
        .mt(px(2.))
        .px(px(9.))
        .py(px(4.))
        .rounded(px(ui::RADIUS_SM))
        .border_l_2()
        .border_color(ui.accent)
        .bg(UiColors::tint(ui.accent, 0.09))
}

/// A title in the accent over one line of text.
pub(in crate::ui::conversation::view) fn quote_lines(
    title: SharedString,
    text: &str,
    ui: UiColors,
) -> gpui::Div {
    // The title's height stays while the message answered is still being fetched.
    let title = match title.is_empty() {
        true => SharedString::from("\u{00A0}"),
        false => title,
    };
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .text_size(px(theme::TEXT_SM))
        .line_height(px(17.))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ui.accent_text)
                .truncate()
                .child(title),
        )
        .child(
            div()
                .text_color(ui.text_soft)
                .truncate()
                .child(text.replace('\n', " ")),
        )
}

/// The strip over the field: an icon, what it is about (a quote, the message being edited), ×.
pub(in crate::ui::conversation::view) fn field_bar(
    glyph: IconName,
    lines: gpui::Div,
    close: gpui::Stateful<gpui::Div>,
    ui: UiColors,
) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(9.))
        .px(px(4.))
        .pb(px(7.))
        .border_b_1()
        .border_color(ui.divider)
        .child(icon(glyph, ui.accent_text).size(px(15.)))
        .child(lines.flex_1())
        .child(close)
}
