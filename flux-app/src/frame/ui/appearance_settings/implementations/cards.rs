use gpui::prelude::*;
use gpui::{AnyElement, Div, ElementId, IntoElement, Stateful, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::motion::{self, TransitionExt};
use crate::base::theme::UiColors;

/// A card under the mouse lifts this far; held down, it gives way to this scale (less than a
/// button's: a card is large).
const CARD_LIFT: f32 = 2.;

const CARD_PRESS: f32 = 0.98;

/// A card to choose (a theme, a look of the window): it lifts a little under the mouse and gives
/// way when held down, springing back when let go.
pub(in crate::frame::ui::appearance_settings) fn card_base(
    id: impl Into<ElementId>,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .flex()
        .flex_col()
        .gap_2()
        .p_1p5()
        .rounded(px(ui::RADIUS_LG))
        .border_2()
        .cursor_pointer()
        .hover(move |style| {
            style
                .bg(ui.hover)
                .transform_translate(px(0.), px(-CARD_LIFT))
        })
        .active(|style| style.transform_scale(CARD_PRESS))
}

/// A card's border: accent when chosen, crossfading as the choice moves ([`motion::FADE`]).
pub(in crate::frame::ui::appearance_settings) fn card_selection(
    card: Stateful<Div>,
    id: impl Into<ElementId>,
    selected: bool,
    ui: UiColors,
) -> impl IntoElement {
    card.with_transition(
        id,
        if selected {
            ui.accent
        } else {
            ui.island_border
        },
        motion::FADE,
        |card, color| card.border_color(color),
    )
}

/// The check of the chosen card: it pops in as the card is chosen.
pub(in crate::frame::ui::appearance_settings) fn card_check(
    id: impl Into<ElementId>,
    ui: UiColors,
) -> AnyElement {
    motion::Appear::pop((0.5, 0.5))
        .curve(motion::BOUNCE)
        .scale(0.4)
        .apply(id, icon(IconName::Check, ui.accent_text).size(px(14.)))
}
