//! The cards something is chosen by: a picture with a name under it.

use gpui::prelude::*;
use gpui::{AnyElement, Div, ElementId, SharedString, Stateful, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::params::by_keys;
use crate::base::theme::{self, UiColors};

/// The corners of the picture in a card.
pub(in crate::frame::ui::settings_look) const CARD_RADIUS: f32 = 7.;

/// A card with `picture` of this `height`; the page adds what a click does. The chosen one has the
/// accent's frame; `mark` stands at the right of the name.
pub(in crate::frame::ui::settings_look) fn choice_card(
    id: impl Into<ElementId>,
    picture: impl IntoElement,
    height: f32,
    name: impl Into<SharedString>,
    mark: Option<AnyElement>,
    selected: bool,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .min_w_0()
        .p(px(3.))
        .flex()
        .flex_col()
        .rounded(px(ui::RADIUS_MD))
        .bg(ui.island)
        .border_1()
        .border_color(ui.island_border)
        .cursor_pointer()
        .hover(move |card| card.bg(ui.hover))
        .active(move |card| card.bg(ui.pressed))
        .focusable()
        .tab_index(0)
        .when(by_keys(), |card| {
            card.focus(move |card| card.border_color(ui.focus_border).bg(ui.accent_soft))
        })
        .child(
            div()
                .relative()
                .w_full()
                .h(px(height))
                .flex_none()
                .rounded(px(CARD_RADIUS))
                .child(picture),
        )
        .child(
            div()
                .h(px(28.))
                .px(px(6.))
                .flex()
                .items_center()
                .gap_1p5()
                .text_size(px(theme::TEXT_SM + 0.5))
                .child(div().flex_1().min_w_0().truncate().child(name.into()))
                .children(mark),
        )
        .when(selected, |card| card.child(picked(ui)))
}

/// The accent's frame over a chosen card.
fn picked(ui: UiColors) -> Div {
    div()
        .absolute()
        .top(px(-1.))
        .left(px(-1.))
        .right(px(-1.))
        .bottom(px(-1.))
        .rounded(px(ui::RADIUS_MD))
        .border_2()
        .border_color(ui.accent)
}

/// The tick of a chosen card.
pub(in crate::frame::ui::settings_look) fn tick(ui: UiColors) -> AnyElement {
    icon(IconName::CheckCircle, ui.accent_text)
        .size(px(14.))
        .into_any_element()
}
