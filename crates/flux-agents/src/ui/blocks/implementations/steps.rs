use gpui::prelude::*;
use gpui::{Div, ElementId, Stateful, Transformation, div, px, radians};

use crate::ui::blocks::Step;
use flux_base::components::RADIUS_XS;
use flux_base::icons::{IconName, icon};
use flux_base::motion::{self, TransitionExt};
use flux_base::theme::{self, UiColors};

/// Where a step's body starts: under its title, past the icon.
const BODY_INSET: f32 = 27.;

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

/// A step's line; the caller adds the click that opens its body. In a narrow column the detail
/// gives way first, then the title.
pub(crate) fn step(id: impl Into<ElementId>, step: Step, ui: UiColors) -> Stateful<Div> {
    let whole = step.detail.is_none();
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
        .child(
            div()
                .flex_none()
                .size(px(14.))
                .flex()
                .items_center()
                .justify_center()
                .child(step.icon),
        )
        .child(
            div()
                .map(|title| match whole {
                    true => title.flex_1().min_w_0().truncate(),
                    false => title.flex_none(),
                })
                .child(step.title),
        )
        .children(
            step.detail
                .map(|detail| div().flex_1().min_w_0().flex().child(detail)),
        )
        .children(step.meta.map(|meta| {
            div()
                .flex_none()
                .max_w(gpui::relative(0.45))
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(meta)
        }))
        .children(step.open.map(|open| step_chevron(open, ui)))
}

/// What a step opens to, under its title.
pub(crate) fn step_body() -> Div {
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .ml(px(BODY_INSET))
        .mr(px(8.))
        .pt(px(2.))
        .pb(px(8.))
}

/// Points right, and turns down as the line opens (`POP`). The line's id scopes the turn.
pub(crate) fn step_chevron(open: bool, ui: UiColors) -> impl IntoElement {
    icon(IconName::ChevronRight, ui.text_muted)
        .size(px(12.))
        .with_transition(
            "chevron",
            if open { 1. } else { 0. },
            motion::POP,
            |chevron, turn: f32| {
                chevron.with_transformation(Transformation::rotate(radians(
                    turn * std::f32::consts::FRAC_PI_2,
                )))
            },
        )
}
