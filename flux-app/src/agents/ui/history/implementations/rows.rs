use gpui::prelude::*;
use gpui::{Div, div, px};

use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};

/// A git branch in a row: a small violet chip, as in the title bar.
pub(in crate::agents::ui::history) fn branch_chip(branch: &str, ui: UiColors) -> Div {
    div()
        .flex_none()
        .max_w(px(140.))
        .h(px(18.))
        .px_1p5()
        .flex()
        .items_center()
        .gap_1()
        .rounded(px(9.))
        .bg(UiColors::tint(ui.violet, 0.12))
        .text_size(px(theme::TEXT_XS))
        .text_color(ui.violet)
        .child(icon(IconName::Branch, ui.violet).size(px(11.)).flex_none())
        .child(div().min_w_0().truncate().child(branch.to_string()))
}
