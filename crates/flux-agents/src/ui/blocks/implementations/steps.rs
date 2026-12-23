use gpui::prelude::*;
use gpui::{Div, ElementId, Stateful, div, px};

use crate::ui::blocks::Step;
use flux_base::components::RADIUS_XS;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

/// The timeline the steps stand on; their bodies go between them.
pub(crate) fn steps(ui: UiColors) -> Div {
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(1.))
        .pl(px(12.))
        .border_l_1()
        .border_color(ui.divider)
}

/// A step's line; the caller adds the click that opens its body.
pub(crate) fn step(id: impl Into<ElementId>, step: Step, ui: UiColors) -> Stateful<Div> {
    let chevron = step.open.map(|open| {
        let name = if open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        icon(name, ui.text_muted).size(px(12.))
    });
    div()
        .id(id)
        .w_full()
        .min_w_0()
        .min_h(px(28.))
        .flex()
        .items_center()
        .gap(px(7.))
        .pl(px(6.))
        .pr(px(8.))
        .rounded(px(RADIUS_XS))
        .text_size(px(theme::TEXT_MD))
        .text_color(ui.text_soft)
        .when(step.open.is_some(), |line| {
            line.cursor_pointer()
                .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
        })
        .child(icon(step.icon, ui.text_muted).size(px(14.)))
        .child(div().flex_none().child(step.title))
        .child(div().flex_1().min_w_0().truncate().children(step.detail))
        .children(step.meta.map(|meta| {
            div()
                .flex_none()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(meta)
        }))
        .children(chevron)
}
