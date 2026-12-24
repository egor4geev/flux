use gpui::prelude::*;
use gpui::{Div, FontWeight, SharedString, div, px};

use crate::ui::rows::ChipKind;
use flux_base::components as ui;
use flux_base::icons::icon;
use flux_base::theme::UiColors;

/// A long name is cut here.
const WIDEST: f32 = 170.;

/// The chip of a branch or a tag.
pub(crate) fn chip(name: impl Into<SharedString>, kind: ChipKind, ui: UiColors) -> Div {
    let (glyph, fill, color) = kind.look(ui);
    div()
        .flex_shrink()
        .min_w(px(40.))
        .max_w(px(WIDEST))
        .h(px(18.))
        .pl(px(5.))
        .pr(px(6.))
        .flex()
        .items_center()
        .gap_1()
        .overflow_hidden()
        .whitespace_nowrap()
        .rounded(px(ui::RADIUS_XS))
        .bg(fill)
        .text_size(px(11.))
        .text_color(color)
        .when(kind == ChipKind::Current, |chip| {
            chip.font_weight(FontWeight::SEMIBOLD)
        })
        .child(icon(glyph, color).size(px(11.)).flex_none())
        .child(div().min_w_0().truncate().child(name.into()))
}
