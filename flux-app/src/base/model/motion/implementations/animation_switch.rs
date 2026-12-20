//! Animations on or off: the setting, the system's "Reduce motion", gpui's fades.

use std::cell::Cell;
use std::time::{Duration, Instant};

use gpui::{App, InteractionTransitions};

use crate::base::model::motion::{EXIT, HOVER_IN, HOVER_OUT, PRESS_IN, RELEASE, ease_out_cubic};

use crate::base::services::motion::{slow_motion, system_reduce_motion};

// --- On or off ---

thread_local! {
    /// Settings → Appearance → Interface → Animations.
    static SETTING: Cell<bool> = const { Cell::new(true) };
    /// macOS's "Reduce motion", and when it was last asked.
    static REDUCE: Cell<Option<(Instant, bool)>> = const { Cell::new(None) };
}

/// How often the system's "Reduce motion" is asked again.
const REDUCE_RECHECK: Duration = Duration::from_secs(2);

/// Animations are on: the setting, and macOS's "Reduce motion" off. Cheap — call it in render.
pub fn enabled() -> bool {
    SETTING.with(Cell::get) && !reduce_motion()
}

/// macOS's "Reduce motion" (System Settings → Accessibility → Display), asked at most every two
/// seconds; a change turns the hover fades off or on at once.
pub fn reduce_motion() -> bool {
    let now = Instant::now();
    if let Some((asked, reduce)) = REDUCE.with(Cell::get)
        && now.duration_since(asked) < REDUCE_RECHECK
    {
        return reduce;
    }
    let reduce = system_reduce_motion();
    let changed = REDUCE
        .with(Cell::get)
        .is_some_and(|(_, before)| before != reduce);
    REDUCE.with(|cell| cell.set(Some((now, reduce))));
    if changed {
        push_interactions();
    }
    reduce
}

/// Applies the setting (at startup and when it changes): the hover and press fades of every
/// element follow it.
pub fn apply(cx: &App) {
    SETTING.with(|cell| cell.set(crate::base::settings::animations(cx)));
    push_interactions();
}

/// How soon after a tooltip the next one shows at once, without the hover delay: moving along a
/// toolbar, each button says what it is as the pointer gets there. Not an animation — on with the
/// animations off too.
pub const TOOLTIP_HANDOFF: Duration = Duration::from_millis(500);

/// Hands gpui the fades of hover and press styles, or none, and how tooltips go: fading out
/// ([`EXIT`]), or at once.
fn push_interactions() {
    let on = SETTING.with(Cell::get) && !REDUCE.with(Cell::get).is_some_and(|(_, reduce)| reduce);
    let slow = slow_motion();
    gpui::set_tooltip_transitions(Some(gpui::TooltipTransitions {
        handoff: TOOLTIP_HANDOFF,
        exit: if on { EXIT.duration() } else { Duration::ZERO },
        easing: ease_out_cubic,
    }));
    gpui::set_interaction_transitions(on.then_some(InteractionTransitions {
        hover_in: HOVER_IN.mul_f32(slow),
        hover_out: HOVER_OUT.mul_f32(slow),
        press_in: PRESS_IN.mul_f32(slow),
        press_out: RELEASE.duration(),
        easing: ease_out_cubic,
        release_easing: release,
    }));
}

/// The release of a pressed element: [`RELEASE`] as a plain function, for gpui.
fn release(t: f32) -> f32 {
    RELEASE.ease(t)
}
