//! The card and the way back over the conversation of a subagent, of any agent.

use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, SharedString, Stateful, div, px};

use crate::region_status::pulse;
use crate::transcript;
use crate::ui::agent_view::Head;
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion;
use flux_base::theme::{self, UiColors};

/// The way back over the card: the crumbs, then `head`, in the conversation's column.
pub(crate) fn head_over(crumbs: Vec<AnyElement>, head: Head, ui: UiColors) -> AnyElement {
    transcript::column(
        div()
            .w_full()
            .min_w_0()
            .pt(px(8.))
            .pb(px(6.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .min_w_0()
                    .ml(px(-6.))
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .overflow_hidden()
                    .children(crumbs),
            )
            .child(card(head, ui)),
    )
    .flex_none()
    .into_any_element()
}

/// A crumb: the conversation above, by its title; the first one with the arrow back.
pub(crate) fn crumb(
    id: impl Into<gpui::ElementId>,
    title: impl Into<SharedString>,
    back: bool,
    ui: UiColors,
) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_shrink()
        .min_w(px(48.))
        .max_w(px(320.))
        .h(px(26.))
        .px(px(6.))
        .flex()
        .items_center()
        .gap(px(7.))
        .rounded(px(ui::RADIUS_SM))
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .when(back, |crumb| {
            let arrow = icon(IconName::ArrowLeft, ui.text_muted).size(px(14.));
            crumb.child(arrow.flex_none())
        })
        .child(div().min_w_0().truncate().child(title.into()))
}

/// A crumb that goes somewhere.
pub(crate) fn live_crumb(crumb: Stateful<gpui::Div>, ui: UiColors) -> Stateful<gpui::Div> {
    crumb
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
        .active(motion::press)
}

/// Stop on the card.
pub(crate) fn stop_button(id: impl Into<gpui::ElementId>, ui: UiColors) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(24.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(ui::RADIUS_SM))
        .text_color(ui.text_soft)
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
        .active(motion::press)
        .child(icon(IconName::Stop, ui.text_muted).size(px(12.)))
        .child(tr("Stop"))
}

fn card(head: Head, ui: UiColors) -> AnyElement {
    let mark = match head.mark {
        Some(name) => icon(name, head.color).size(px(14.)).into_any_element(),
        None => pulse(
            "claude-agent-head-pulse",
            div().size(px(7.)).rounded(px(4.)).bg(head.color),
        ),
    };
    let dim = |text: String| div().min_w_0().truncate().text_color(ui.dim).child(text);
    div()
        .w_full()
        .min_w_0()
        .px(px(12.))
        .py(px(8.))
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(12.))
        .gap_y(px(4.))
        .rounded(px(ui::RADIUS_MD))
        .border_1()
        .border_color(ui.divider)
        .bg(ui.input_background)
        .text_size(px(theme::TEXT_SM))
        .child(
            div()
                .flex_1()
                .min_w(px(180.))
                .min_h(px(24.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(div().flex_none().child(head.icon))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(theme::TEXT_MD))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ui.foreground)
                        .child(trf("Agent · {0}", &[&head.title])),
                )
                .when(!head.meta.is_empty(), |row| {
                    row.child(dim(head.meta.join(" · ")).flex_shrink())
                })
                .children(head.place),
        )
        .child(
            div()
                .min_w_0()
                .max_w_full()
                .flex()
                .items_center()
                .gap(px(7.))
                .child(div().flex_none().child(mark))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(head.color)
                        .child(head.state),
                )
                .children(head.totals.map(dim))
                .children(head.stop),
        )
        .into_any_element()
}
