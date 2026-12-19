//! The focus ring and halo of fields and buttons.

use gpui::prelude::*;
use gpui::{BoxShadow, ElementId, IntoElement, point, px};

use crate::base::motion::{self, TransitionExt};
use crate::base::theme::UiColors;

/// How wide the focus ring is, and how wide it comes in before it closes around the field.
const RING_SPREAD: f32 = 3.;

const HALO_SPREAD: f32 = 10.;

/// The focus ring `t` of the way in (0 → 1, a spring overshooting a little). Coming in, it starts
/// wide, soft and clear and closes around the field, as macOS draws it; going away, it only fades.
pub fn focus_ring_at(ui: UiColors, t: f32, coming: bool) -> Vec<BoxShadow> {
    let (spread, blur) = if coming {
        // Past 1, the overshoot, it draws a hair tighter before it settles.
        (
            motion::lerp(RING_SPREAD, HALO_SPREAD, 1. - t),
            4. * (1. - t).max(0.),
        )
    } else {
        (RING_SPREAD, 0.)
    };
    vec![BoxShadow {
        color: ui.focus_ring.opacity(t),
        offset: point(px(0.), px(0.)),
        blur_radius: px(blur),
        spread_radius: px(spread.max(0.)),
    }]
}

/// A field's focus ring ([`focus_ring_at`]) that comes and goes: on focus the halo comes in wide and settles around
/// the field ([`motion::POP`]), on blur it fades ([`motion::FADE`]). `id` keeps it between frames
/// (unique among the field's siblings); a field that is drawn focused at once has its ring at once.
/// Not on the path of typing: it moves when the focus does.
pub fn focus_halo<E: Styled + IntoElement + 'static>(
    element: E,
    id: impl Into<ElementId>,
    focused: bool,
    ui: UiColors,
) -> motion::Transition<E, f32> {
    focus_transition(element, id, focused, false, ui)
}

/// [`focus_halo`] for a field whose border is [`UiColors::input_border`] at rest: the border turns
/// to [`UiColors::focus_border`] with the ring.
pub fn focus_field<E: Styled + IntoElement + 'static>(
    element: E,
    id: impl Into<ElementId>,
    focused: bool,
    ui: UiColors,
) -> motion::Transition<E, f32> {
    focus_transition(element, id, focused, true, ui)
}

fn focus_transition<E: Styled + IntoElement + 'static>(
    element: E,
    id: impl Into<ElementId>,
    focused: bool,
    border: bool,
    ui: UiColors,
) -> motion::Transition<E, f32> {
    let (target, curve) = if focused {
        (1., motion::POP)
    } else {
        (0., motion::FADE)
    };
    element.with_transition(id, target, curve, move |element, t| {
        let element = if border {
            element.border_color(motion::mix(ui.input_border, ui.focus_border, t))
        } else {
            element
        };
        if t <= 0. {
            element
        } else {
            element.shadow(focus_ring_at(ui, t, focused))
        }
    })
}
