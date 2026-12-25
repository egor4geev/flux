use gpui::prelude::*;
use gpui::{App, Div, ElementId, Stateful, div, px};

use crate::model::targets::BoundLabel;
use crate::ui::inspector::insp_hint;
use crate::view::catalog;
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

/// A bound target's chip (the caller adds its text or a remove button).
pub(in crate::ui::targets) fn target_chip(
    id: impl Into<ElementId>,
    private: bool,
    dim: bool,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .max_w_full()
        .min_w_0()
        .h(px(26.))
        .pl(px(9.))
        .pr(px(6.))
        .rounded(px(7.))
        .border_1()
        .border_color(ui.input_border)
        .flex()
        .items_center()
        .gap(px(5.))
        .text_size(px(theme::TEXT_SM))
        .when(dim, |chip| chip.text_color(ui.text_muted))
        .when(private, |chip| {
            chip.child(icon(IconName::Hidden, ui.violet).size(px(12.)).flex_none())
        })
}

/// The text of a bound target's chip.
pub(in crate::ui::targets) fn label_text(label: &BoundLabel, ui: UiColors) -> Div {
    div()
        .min_w_0()
        .truncate()
        .when(*label == BoundLabel::Unavailable, |text| {
            text.text_color(ui.text_muted)
        })
        .child(label.text())
}

pub(in crate::ui::targets) fn choose_button(id: &'static str, ui: UiColors) -> Stateful<Div> {
    ui::text_icon_button(id, IconName::Chat, tr("Choose a chat…"), ui)
}

/// The hint of a block bound to a hidden chat.
pub(in crate::ui::targets) fn hidden_hint(plugin: &str, ui: UiColors, cx: &App) -> Div {
    let text = trf(
        "A hidden chat works after the hidden chats phrase is entered in {0} — until you quit Flux.",
        &[&catalog::plugin_display_name(plugin, cx)],
    );
    div()
        .flex()
        .items_start()
        .gap(px(6.))
        .child(
            icon(IconName::Hidden, ui.violet)
                .size(px(13.))
                .flex_none()
                .mt(px(1.)),
        )
        .child(insp_hint(text, ui).flex_1().min_w_0())
}
