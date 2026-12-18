use gpui::prelude::*;
use gpui::{Div, div, px};

use crate::base::components as ui;
use crate::base::theme::{self, UiColors};
use crate::i18n::tr;

/// How deep the veil over the window is: the picture stands out, as in a photo viewer (a dialog's
/// shade is much lighter).
const VEIL: f32 = 0.6;

/// The veil over the window under the popup; it takes the window's clicks.
pub fn veil(ui: UiColors) -> Div {
    div().occlude().bg(UiColors::tint(ui.shadow, VEIL))
}

/// Over a picture whose full size is on the way: a spinner and "Loading…" in a pill in the
/// middle, white on dark glass in both themes as over a picture in the chat. It takes no clicks.
pub(in crate::media::ui::image_popup) fn loading_pill(index: usize) -> Div {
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
pub(in crate::media::ui::image_popup) fn separator(ui: UiColors) -> Div {
    div().flex_none().w(px(1.)).h(px(16.)).mx_1().bg(ui.divider)
}
