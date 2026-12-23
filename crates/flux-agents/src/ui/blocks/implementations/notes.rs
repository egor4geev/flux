use gpui::prelude::*;
use gpui::{Div, Hsla, SharedString, div, px};

use flux_base::components::RADIUS_XS;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

/// A quiet line about what happened: "Allowed · cargo update", "The plan is approved".
pub(crate) fn note(
    glyph: IconName,
    color: Hsla,
    text: impl Into<SharedString>,
    ui: UiColors,
) -> Div {
    div()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .child(icon(glyph, color).size(px(14.)))
        .child(div().min_w_0().child(text.into()))
}

/// The command a permission is about, in the code's font.
pub(crate) fn code_line(text: impl Into<SharedString>, ui: UiColors) -> Div {
    div()
        .w_full()
        .min_w_0()
        .px(px(12.))
        .py(px(3.))
        .rounded(px(RADIUS_XS))
        .bg(ui.hover)
        .font_family(theme::code_font())
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.foreground)
        .child(text.into())
}
