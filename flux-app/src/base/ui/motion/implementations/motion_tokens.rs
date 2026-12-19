//! The tokens: the curves and scales of appearing, leaving, hovering and pressing.

use std::time::Duration;

use gpui::Styled;

use crate::base::api::Easing;
use crate::base::ui::motion::Curve;

// --- Tokens ---

/// Popovers, menus, pickers and dialogs appearing: quick, with a hair of overshoot.
pub const POP: Curve = Curve::spring(0.34, 0.8);

/// What comes in from outside and settles — notification cards, badges, a switch's knob, a
/// checkmark: a visible, friendly bounce.
pub const BOUNCE: Curve = Curve::spring(0.42, 0.66);

/// Layout — panels opening and closing, tabs moving apart, a highlight gliding to its new place,
/// rows unfolding: no overshoot.
pub const SMOOTH: Curve = Curve::spring(0.38, 1.0);

/// A pressed element let go: it springs back past its size and settles.
pub const RELEASE: Curve = Curve::spring(0.3, 0.55);

/// Scrolling to a place (go to definition, the next match, Page Down): quick to start, soft to
/// stop.
pub const SCROLL: Curve = Curve::eased(Duration::from_millis(240), Easing::OutQuint);

/// Content changing in place: a crossfade.
pub const FADE: Curve = Curve::eased(Duration::from_millis(160), Easing::OutCubic);

/// Leaving: quicker than coming.
pub const EXIT: Curve = Curve::eased(Duration::from_millis(130), Easing::OutCubic);

/// Into a hover style, and back out of it (slower, so a row the mouse left fades behind it).
pub const HOVER_IN: Duration = Duration::from_millis(70);

pub const HOVER_OUT: Duration = Duration::from_millis(220);

/// Into a press style: the feedback of a mouse down, almost at once.
pub const PRESS_IN: Duration = Duration::from_millis(60);

/// A popover or a menu grows out of its anchor from this scale.
pub const POP_SCALE: f32 = 0.9;

/// A dialog or a picker in the middle of the window grows from this scale.
pub const DIALOG_SCALE: f32 = 0.95;

/// A button held down shrinks to this ([`press`]).
pub const PRESS_SCALE: f32 = 0.95;

/// What leaves shrinks to this as it fades.
pub const EXIT_SCALE: f32 = 0.97;

/// How far a card or a panel slides in from its edge.
pub const SLIDE: f32 = 24.;

/// The press of an icon button, a chip, a primary button: shrinks while held, springs back when let
/// go — for an element's `active` style (`.active(motion::press)`; with `.hover`, set it once).
pub fn press(style: gpui::StyleRefinement) -> gpui::StyleRefinement {
    style.transform_scale(PRESS_SCALE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_start_at_zero_and_end_at_one() {
        for curve in [POP, BOUNCE, SMOOTH, RELEASE, SCROLL, FADE, EXIT] {
            assert_eq!(curve.ease(0.), 0.);
            assert_eq!(curve.ease(1.), 1.);
            // Close to the end, a spring has settled.
            assert!((curve.ease(0.999) - 1.).abs() < 0.01, "{curve:?}");
        }
    }

    #[test]
    fn springs_overshoot_only_when_underdamped() {
        let peak = |curve: Curve| {
            (1..100)
                .map(|i| curve.ease(i as f32 / 100.))
                .fold(0., f32::max)
        };
        assert!(peak(BOUNCE) > 1.03, "a bounce shows");
        assert!(
            peak(POP) > 1.0 && peak(POP) < 1.03,
            "a pop overshoots by a hair"
        );
        assert!(peak(SMOOTH) <= 1.0, "layout never overshoots");
    }

    #[test]
    fn spring_durations_stay_short() {
        for curve in [POP, BOUNCE, SMOOTH, RELEASE] {
            let ms = curve.duration().as_millis();
            assert!((250..=700).contains(&ms), "{curve:?}: {ms} ms");
        }
    }
}
