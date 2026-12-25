use gpui::prelude::*;
use gpui::{Div, div, px};

use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::theme::{self, UiColors};

/// Over a picture whose full size is on the way: a spinner and "Loading…" in a pill in the
/// middle, white on dark glass in both themes as over a picture in the chat. It takes no clicks.
pub(in crate::ui::image_popup) fn loading_pill(index: usize) -> Div {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(30.))
                .px(px(12.))
                .rounded_full()
                .bg(gpui::black().opacity(0.6))
                .text_size(px(theme::TEXT_SM))
                .text_color(gpui::white())
                .child(ui::pulse_dot(
                    ("image-popup-loading", index),
                    8.,
                    gpui::white(),
                ))
                .child(tr("Loading…")),
        )
}

/// A thin line between the toolbar's groups.
pub(in crate::ui::image_popup) fn separator(ui: UiColors) -> Div {
    div().flex_none().w(px(1.)).h(px(16.)).mx_1().bg(ui.divider)
}
