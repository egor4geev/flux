//! The labels of branches and tags: their style (the refs of a section are in `model::log::view`).

use flux_git::RefKind;
use gpui::prelude::*;
use gpui::{FontWeight, Hsla, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::git::model::log::view::Label;

/// A branch / tag label's icon and color: the current branch — the accent, local — green, remote —
/// violet, tags — amber.
pub(in crate::git::ui::log::view) fn label_style(
    kind: RefKind,
    current: bool,
    ui: &UiColors,
) -> (IconName, Hsla) {
    match kind {
        _ if current => (IconName::Branch, ui.accent),
        RefKind::Local => (IconName::Branch, ui.green),
        RefKind::Remote => (IconName::Branch, ui.violet),
        RefKind::Tag => (IconName::Tag, ui.amber),
    }
}

pub(in crate::git::ui::log::view) fn render_label(label: &Label, ui: UiColors) -> impl IntoElement {
    let (glyph, color) = label_style(label.kind, label.current, &ui);
    div()
        .flex_shrink()
        .min_w(px(56.))
        .max_w(px(140.))
        .overflow_hidden()
        .h(px(18.))
        .px_1p5()
        .flex()
        .items_center()
        .gap_1()
        .rounded(px(ui::RADIUS_XS))
        .bg(UiColors::tint(color, 0.16))
        .text_color(color)
        .text_size(px(theme::TEXT_XS))
        .when(label.current, |label| {
            label.font_weight(FontWeight::SEMIBOLD)
        })
        .child(icon(glyph, color).size(px(11.)).flex_none())
        .child(div().min_w_0().truncate().child(label.name.clone()))
}
