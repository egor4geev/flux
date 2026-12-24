use gpui::prelude::*;
use gpui::{AnyElement, Corner, Pixels, Point, anchored, deferred, px};

use flux_base::components as ui;
use flux_base::motion::{self, TransitionExt};
use flux_base::popup;
use flux_base::theme::UiColors;

/// The card's focus ring, as [`ui::focus_field`] draws a field's: it comes in wide and settles
/// around the card when the field takes focus ([`motion::POP`]), fades when it leaves
/// ([`motion::FADE`]). In shell mode it stays, green: entering and leaving the mode crossfade the
/// colors.
pub(in crate::ui::composer) fn card_ring(
    card: gpui::Stateful<gpui::Div>,
    focused: bool,
    shell: bool,
    ui: UiColors,
) -> impl IntoElement {
    let on = focused || shell;
    let target = (if on { 1. } else { 0. }, if shell { 1. } else { 0. });
    let curve = if on { motion::POP } else { motion::FADE };
    card.with_transition(
        "claude-composer-ring",
        target,
        curve,
        move |card, (t, green)| {
            let ui = UiColors {
                focus_border: motion::mix(ui.focus_border, ui.success, green),
                focus_ring: motion::mix(ui.focus_ring, UiColors::tint(ui.success, 0.2), green),
                ..ui
            };
            let card =
                card.border_color(motion::mix(ui.foreground.opacity(0.18), ui.focus_border, t));
            if t <= 0. {
                card
            } else {
                card.shadow(ui::focus_ring_at(ui, t, on))
            }
        },
    )
}

/// A picker's menu over the window, its bottom-left corner at `corner` (above the chip); near the
/// window's edge it is shifted inward.
pub(in crate::ui::composer) fn place_menu(
    corner: Point<Pixels>,
    view: impl IntoElement,
) -> AnyElement {
    deferred(
        anchored()
            .anchor(Corner::BottomLeft)
            .position(corner)
            .snap_to_window_with_margin(px(popup::WINDOW_MARGIN))
            .child(view),
    )
    .with_priority(1)
    .into_any_element()
}
