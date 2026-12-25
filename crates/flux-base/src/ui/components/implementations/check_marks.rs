//! Checkboxes and radio buttons with their animated marks.

use gpui::prelude::*;
use gpui::{Div, Stateful, div, px};

use crate::icons::{IconName, icon};
use crate::motion::{self, TransitionExt};
use crate::theme::UiColors;
use crate::ui::components::CheckState;

/// Size of a checkbox.
const CHECKBOX_SIZE: f32 = 16.;

const CHECKBOX_RADIUS: f32 = 5.;

/// What a checkmark or a radio's dot grows from as it pops in.
const MARK_SCALE: f32 = 0.4;

/// A mark coming in pops with a bounce; going away, it is gone quicker.
fn mark_curve(on: bool) -> motion::Curve {
    if on { motion::BOUNCE } else { motion::FADE }
}

/// A checkbox: empty, checked (accent with a check), or partly checked (accent with a dash).
/// Checked, the accent floods in and the mark pops; unchecked, both fade. Between checked and
/// partly checked the accent stays and the marks swap: the new one pops in as the old one shrinks
/// away.
pub fn checkbox(id: impl Into<gpui::ElementId>, state: CheckState, ui: UiColors) -> Stateful<Div> {
    checkbox_of(id, state, [CHECKBOX_SIZE, CHECKBOX_RADIUS, 12.], ui)
}

/// A [`checkbox`] beside a line of code (a diff's block).
pub fn small_checkbox(
    id: impl Into<gpui::ElementId>,
    state: CheckState,
    ui: UiColors,
) -> Stateful<Div> {
    checkbox_of(id, state, [13., 4., 9.], ui)
}

/// A checkbox of a size, with the radius of its corners and the size of its mark.
fn checkbox_of(
    id: impl Into<gpui::ElementId>,
    state: CheckState,
    [size, radius, mark_size]: [f32; 3],
    ui: UiColors,
) -> Stateful<Div> {
    let on = state != CheckState::Unchecked;
    // How much of the fill, the check and the dash shows.
    let target = match state {
        CheckState::Checked => [1., 1., 0., 0.],
        CheckState::Partial => [1., 0., 1., 0.],
        CheckState::Unchecked => [0., 0., 0., 0.],
    };
    // A mark, `t` of the way in (past 1: the bounce's overshoot).
    let mark = move |name: IconName, t: f32| {
        (t > 0.).then(|| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .opacity(t.min(1.))
                .child(
                    icon(name, ui.accent_label())
                        .size(px(mark_size))
                        .transform_scale(motion::lerp(MARK_SCALE, 1., t)),
                )
        })
    };
    div()
        .id(id)
        .flex_none()
        .relative()
        .size(px(size))
        .rounded(px(radius))
        .border_1()
        .cursor_pointer()
        .when(on, |check| check.border_color(ui.accent))
        .when(!on, move |check| {
            check
                .border_color(ui.dim)
                .hover(move |style| style.border_color(ui.foreground))
        })
        .child(
            // Over the border too: the fill is the whole box.
            div()
                .absolute()
                .top(px(-1.))
                .left(px(-1.))
                .size(px(size))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius))
                .with_transition(
                    "mark",
                    target,
                    mark_curve(on),
                    move |fill, [t, check, dash, _]| {
                        if t <= 0. {
                            return fill;
                        }
                        fill.bg(ui.accent)
                            .opacity(t.min(1.))
                            .children(mark(IconName::Check, check))
                            .children(mark(IconName::Minus, dash))
                    },
                ),
        )
}

/// A radio button: a ring, with an accent dot when selected (Update Project's Merge / Rebase). The
/// dot pops in with a bounce.
pub fn radio(id: impl Into<gpui::ElementId>, selected: bool, ui: UiColors) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .size(px(CHECKBOX_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(CHECKBOX_SIZE / 2.))
        .border_1()
        .cursor_pointer()
        .when(selected, |radio| radio.border_color(ui.accent))
        .when(!selected, move |radio| {
            radio
                .border_color(ui.dim)
                .hover(move |style| style.border_color(ui.foreground))
        })
        .child(div().with_transition(
            "dot",
            if selected { 1. } else { 0. },
            mark_curve(selected),
            move |dot, t| {
                if t <= 0. {
                    return dot;
                }
                dot.size(px(8.))
                    .rounded(px(4.))
                    .bg(ui.accent)
                    .opacity(t.min(1.))
                    .transform_scale(motion::lerp(MARK_SCALE, 1., t))
            },
        ))
}
