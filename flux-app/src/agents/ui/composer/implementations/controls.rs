use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, Hsla, PathBuilder, SharedString, canvas, div, point, px,
};

use crate::base::components as ui;
use crate::base::motion::{self, TransitionExt};
use crate::base::region_guard::{Refusal, Verdict};
use crate::base::theme::{self, UiColors};

/// The context ring: diameter and line.
const RING_SIZE: f32 = 14.;

const RING_LINE: f32 = 2.;

/// Follows the block of the country check in force (part «Флаг страны»): its refusal while Claude
/// is blocked, kept while the country is checked again after it; `None` once Claude may go, or
/// while a check runs that no block came before (Flux has just started).
pub(crate) fn follow_block(kept: &mut Option<Refusal>, verdict: &Verdict) {
    match verdict.refusal() {
        Some(refusal) => *kept = Some(refusal),
        None if *verdict != Verdict::Checking => *kept = None,
        None => {}
    }
}

/// A pulsing dot: the country is being checked. Animations off: a steady dot.
pub(in crate::agents::ui::composer) fn pulse_dot(id: &'static str, ui: UiColors) -> AnyElement {
    let dot = div().flex_none().size(px(7.)).rounded(px(4.)).bg(ui.accent);
    if !motion::enabled() {
        return dot.into_any_element();
    }
    dot.with_animation(
        id,
        Animation::new(Duration::from_millis(900)).repeat(),
        |dot, delta| dot.opacity(0.3 + 0.7 * (1. - (2. * delta - 1.).abs())),
    )
    .into_any_element()
}

/// How full the context is: a ring that fills clockwise from the top, and the percentage. A new
/// reading (after a turn) glides there, its color with it ([`motion::SMOOTH`]).
pub(in crate::agents::ui::composer) fn context_ring(
    fraction: f32,
    percent: bool,
    tooltip: SharedString,
    ui: UiColors,
) -> impl IntoElement {
    let fraction = fraction.clamp(0., 1.);
    // How alarming it is: 0 calm, 1 a warning (70 %), 2 an error (90 %) — the color glides
    // through the levels.
    let level = if fraction >= 0.9 {
        2.
    } else if fraction >= 0.7 {
        1.
    } else {
        0.
    };
    let label: Option<SharedString> = percent.then(|| format!("{:.0}%", fraction * 100.).into());
    div()
        .id("claude-context-meter")
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .px(px(4.))
        .text_size(px(theme::TEXT_XS))
        .tooltip(ui::tooltip(tooltip, None))
        .with_transition(
            "claude-context-ring",
            (fraction, level),
            motion::SMOOTH,
            move |meter, (fraction, level)| {
                let by_level = |colors: [Hsla; 3]| {
                    if level <= 1. {
                        motion::mix(colors[0], colors[1], level)
                    } else {
                        motion::mix(colors[1], colors[2], level - 1.)
                    }
                };
                let color = by_level([ui.accent_text, ui.warning, ui.error]);
                meter
                    .text_color(by_level([ui.text_muted, ui.warning, ui.error]))
                    .child(ring_canvas(fraction, color, ui.divider))
                    .children(label.clone())
            },
        )
}

/// The ring of [`context_ring`]: the track, and the arc of `fraction` over it.
fn ring_canvas(fraction: f32, color: Hsla, track: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let center = bounds.center();
            let radius = px((RING_SIZE - RING_LINE) / 2.);
            let top = point(center.x, center.y - radius);
            let bottom = point(center.x, center.y + radius);
            let circle = |path: &mut PathBuilder| {
                path.move_to(top);
                path.arc_to(point(radius, radius), px(0.), false, true, bottom);
                path.arc_to(point(radius, radius), px(0.), false, true, top);
            };
            let mut back = PathBuilder::stroke(px(RING_LINE));
            circle(&mut back);
            if let Ok(path) = back.build() {
                window.paint_path(path, track);
            }
            if fraction < 0.005 {
                return;
            }
            let mut arc = PathBuilder::stroke(px(RING_LINE));
            if fraction >= 0.995 {
                circle(&mut arc);
            } else {
                let angle = fraction * std::f32::consts::TAU;
                let end = point(
                    center.x + radius * angle.sin(),
                    center.y - radius * angle.cos(),
                );
                arc.move_to(top);
                arc.arc_to(point(radius, radius), px(0.), fraction > 0.5, true, end);
            }
            if let Ok(path) = arc.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(RING_SIZE))
    .flex_none()
}

/// The byte offset of character `index` in `text`.
pub(in crate::agents::ui::composer) fn char_byte(text: &str, index: usize) -> usize {
    text.char_indices()
        .nth(index)
        .map_or(text.len(), |(byte, _)| byte)
}
