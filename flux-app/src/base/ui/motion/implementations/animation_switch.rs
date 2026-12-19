//! Animations on or off: the setting, the system's "Reduce motion", gpui's fades.

use std::cell::Cell;
use std::time::{Duration, Instant};

use gpui::{App, InteractionTransitions};

use crate::base::ui::motion::{EXIT, HOVER_IN, HOVER_OUT, PRESS_IN, RELEASE, ease_out_cubic};

// --- On or off ---

thread_local! {
    /// Settings → Appearance → Interface → Animations.
    static SETTING: Cell<bool> = const { Cell::new(true) };
    /// macOS's "Reduce motion", and when it was last asked.
    static REDUCE: Cell<Option<(Instant, bool)>> = const { Cell::new(None) };
}

/// How often the system's "Reduce motion" is asked again.
const REDUCE_RECHECK: Duration = Duration::from_secs(2);

/// Scenarios (feature `scenario`): `FLUX_SLOW_MOTION=<factor>` stretches every animation, so a
/// shot taken half a second after its step catches the middle of a transition.
#[cfg(feature = "scenario")]
pub(in crate::base::ui::motion) fn slow_motion() -> f32 {
    static FACTOR: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *FACTOR.get_or_init(|| {
        std::env::var("FLUX_SLOW_MOTION")
            .ok()
            .and_then(|factor| factor.parse::<f32>().ok())
            .filter(|factor| factor.is_finite() && *factor > 0.)
            .unwrap_or(1.)
    })
}

#[cfg(not(feature = "scenario"))]
pub(in crate::base::ui::motion) fn slow_motion() -> f32 {
    1.
}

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

#[cfg(target_os = "macos")]
#[allow(unexpected_cfgs)] // `msg_send!` of objc 0.2 checks a `cargo-clippy` feature.
fn system_reduce_motion() -> bool {
    use objc::runtime::{BOOL, NO, Object};
    use objc::{class, msg_send, sel, sel_impl};
    // SAFETY: AppKit's shared workspace and a BOOL property, on the main thread.
    unsafe {
        let workspace: *mut Object = msg_send![class!(NSWorkspace), sharedWorkspace];
        let reduce: BOOL = msg_send![workspace, accessibilityDisplayShouldReduceMotion];
        reduce != NO
    }
}

/// Windows' "Animation effects" (Settings → Accessibility → Visual effects) is off.
#[cfg(windows)]
fn system_reduce_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut animate: windows_sys::core::BOOL = 1;
    // SAFETY: the call writes one BOOL into `animate`, which outlives it.
    let read = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut animate).cast(), 0)
    };
    read != 0 && animate == 0
}

#[cfg(not(any(target_os = "macos", windows)))]
fn system_reduce_motion() -> bool {
    false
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
