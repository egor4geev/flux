use gpui::prelude::*;
use gpui::{App, FontWeight, SharedString, div, px};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::flows::model::targets::BoundLabel;
use crate::flows::view::catalog;
use crate::i18n::{tr, trf};

/// A section of the Inspector titled by the target's title («Chat»).
pub(in crate::flows::ui::targets) fn target_section(title: String, ui: UiColors) -> gpui::Div {
    div()
        .px_3()
        .py_2p5()
        .border_b_1()
        .border_color(ui.divider)
        .flex()
        .flex_col()
        .gap_2()
        .child(ui::section_label(title, ui))
}

/// A bound target's chip (the caller adds its text or a remove button).
pub(in crate::flows::ui::targets) fn target_chip(
    id: impl Into<gpui::ElementId>,
    private: bool,
    dim: bool,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .max_w_full()
        .min_w_0()
        .pl_2()
        .pr_1()
        .py_1()
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(ui.input_border)
        .bg(ui.input_background)
        .flex()
        .items_center()
        .gap_1p5()
        .text_size(px(theme::TEXT_XS))
        .text_color(if dim { ui.dim } else { ui.foreground })
        .when(private, |c| {
            c.child(icon(IconName::Hidden, ui.violet).size(px(11.)).flex_none())
        })
}

/// The text of a bound target's chip.
pub(in crate::flows::ui::targets) fn label_text(label: &BoundLabel, ui: UiColors) -> gpui::Div {
    div()
        .min_w_0()
        .truncate()
        .when(*label == BoundLabel::Unavailable, |d| d.text_color(ui.dim))
        .child(label.text())
}

pub(in crate::flows::ui::targets) fn choose_button(
    id: &'static str,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(26.))
        .px_2p5()
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(ui.input_border)
        .bg(ui.input_background)
        .flex()
        .items_center()
        .justify_center()
        .gap_1p5()
        .text_size(px(theme::TEXT_XS))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ui.foreground)
        .cursor_pointer()
        .hover(move |s| s.bg(ui.hover))
        .child(icon(IconName::Chat, ui.text_muted).size(px(12.)))
        .child(tr("Choose a chat…"))
}

/// The hint of a block bound to a hidden chat.
pub(in crate::flows::ui::targets) fn hidden_hint(
    plugin: &str,
    ui: UiColors,
    cx: &App,
) -> gpui::Div {
    div()
        .flex()
        .items_start()
        .gap_1p5()
        .text_size(px(theme::TEXT_XS))
        .text_color(ui.text_muted)
        .child(
            icon(IconName::Hidden, ui.violet)
                .size(px(12.))
                .flex_none()
                .mt(px(1.)),
        )
        .child(div().flex_1().min_w_0().child(SharedString::from(trf(
            "A hidden chat works after the hidden chats phrase is entered in {0} — until you quit Flux.",
            &[&catalog::plugin_display_name(plugin, cx)],
        ))))
}
