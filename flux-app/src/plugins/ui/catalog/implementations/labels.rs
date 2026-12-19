use gpui::prelude::*;
use gpui::{AnyElement, Div, Hsla, div, px};

use crate::base::theme::{self, UiColors};
use crate::i18n::tr;

/// A line of quiet text among the buttons.
pub(in crate::plugins::ui::catalog) fn note(text: String, color: Hsla) -> AnyElement {
    div()
        .text_size(px(theme::TEXT_SM))
        .text_color(color)
        .child(text)
        .into_any_element()
}

pub(in crate::plugins::ui::catalog) fn broken_manifest(ui: UiColors) -> Div {
    div().text_color(ui.warning).child(tr(
        "The catalog has a manifest Flux can't read for this plugin",
    ))
}
