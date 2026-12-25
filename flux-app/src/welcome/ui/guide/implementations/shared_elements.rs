use gpui::prelude::*;
use gpui::{AnyElement, Div, FontWeight, SharedString, Stateful, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::params::by_keys;
use crate::base::theme::{self, UiColors};

/// The sentences under a title wrap at this width.
const LEAD_WIDTH: f32 = 600.;

/// The buttons under a slide and on "All set".
pub const BUTTON_HEIGHT: f32 = 32.;

const KEY_ROW: f32 = 33.;

/// A slide's heading: the title, a sentence or two.
pub fn heading(title: impl Into<SharedString>, lead: impl Into<SharedString>, ui: UiColors) -> Div {
    div()
        .max_w(px(LEAD_WIDTH))
        .mb(px(16.))
        .child(
            div()
                .mb(px(5.))
                .text_size(px(21.))
                .line_height(px(26.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.into()),
        )
        .child(
            div()
                .text_size(px(13.5))
                .line_height(px(20.))
                .text_color(ui.text_soft)
                .child(lead.into()),
        )
}

/// The heading of a spacious slide, in the middle under the logo.
pub fn centered_heading(
    title: impl Into<SharedString>,
    lead: impl Into<SharedString>,
    ui: UiColors,
) -> Div {
    div()
        .text_center()
        .child(
            div()
                .text_size(px(25.))
                .line_height(px(31.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.into()),
        )
        .child(
            div()
                .mt(px(11.))
                .w(px(430.))
                .text_size(px(13.5))
                .line_height(px(21.))
                .text_color(ui.text_soft)
                .child(lead.into()),
        )
}

/// A part of a slide: its label, something at the right of it, what is chosen there.
pub fn part(
    label: impl Into<SharedString>,
    side: Option<AnyElement>,
    body: impl IntoElement,
    ui: UiColors,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .child(
            div()
                .min_h(px(28.))
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(ui::section_label(label, ui).text_size(px(theme::TEXT_SM)))
                .children(side),
        )
        .child(body)
}

/// A line of a list of keys: what they do and, at the right edge, the keys.
pub fn key_row(label: impl Into<SharedString>, keys: &str, ui: UiColors) -> Div {
    div()
        .min_h(px(KEY_ROW))
        .flex()
        .items_center()
        .gap(px(10.))
        .border_b_1()
        .border_color(ui.divider)
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
        .child(key_cap(keys, ui))
}

/// The keys of an action in a frame.
pub fn key_cap(keys: &str, ui: UiColors) -> Div {
    div()
        .flex_none()
        .h(px(21.))
        .px(px(6.))
        .flex()
        .items_center()
        .rounded(px(ui::RADIUS_XS))
        .bg(ui.hover)
        .border_1()
        .border_color(ui.island_border)
        .child(ui::keys(keys, ui))
}

/// A quiet button of the bar under the slides; `icon` goes before the label.
pub fn bar_button(
    id: impl Into<gpui::ElementId>,
    icon_name: Option<IconName>,
    label: impl Into<SharedString>,
    ui: UiColors,
) -> Stateful<Div> {
    let button = div()
        .id(id)
        .flex_none()
        .h(px(BUTTON_HEIGHT))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(7.))
        .whitespace_nowrap()
        .rounded(px(ui::RADIUS_SM))
        .text_color(ui.text_soft)
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
        .active(move |style| style.bg(ui.pressed))
        .children(icon_name.map(|name| icon(name, ui.text_soft).size(px(14.))))
        .child(label.into());
    by_tab(button, ui)
}

/// Tab stops at the button and shows it, once the keyboard is what leads.
pub fn by_tab(button: Stateful<Div>, ui: UiColors) -> Stateful<Div> {
    button.focusable().tab_index(0).when(by_keys(), |button| {
        button.focus(move |style| style.shadow(ui::focus_ring_at(ui, 1., false)))
    })
}
