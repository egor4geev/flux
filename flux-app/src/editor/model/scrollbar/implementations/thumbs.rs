//! A thumb's length and how much of it shows: holding and fading.

use std::time::{Duration, Instant};

pub(in crate::editor::model::scrollbar) const MIN_THUMB: f32 = 24.;

/// How long a thumb stays after the editor stops scrolling (or the mouse leaves it), and how long
/// it then fades.
pub(in crate::editor) const HOLD: Duration = Duration::from_millis(1000);

pub(in crate::editor) const FADE: Duration = Duration::from_millis(150);

/// How much of a thumb shows, 0–1: fully while the mouse is over it or drags it (or always, with
/// legacy scroll bars), for `HOLD` after the editor scrolled, then fading out over `FADE`.
pub(in crate::editor) fn thumb_alpha(always: bool, shown: Option<Instant>, now: Instant) -> f32 {
    if always {
        return 1.;
    }
    let Some(shown) = shown else {
        return 0.;
    };
    let since = now.saturating_duration_since(shown);
    if since <= HOLD {
        1.
    } else if since < HOLD + FADE {
        1. - (since - HOLD).as_secs_f32() / FADE.as_secs_f32()
    } else {
        0.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::model::scrollbar::Thumb;

    #[test]
    fn a_long_document_gets_a_thumb_of_the_minimal_length() {
        let thumb = Thumb::new(0., 300., 600., 2_000_000., 1_000_000.).unwrap();
        assert_eq!(thumb.len, MIN_THUMB);
        assert!((thumb.start - (300. - MIN_THUMB) / 2.).abs() < 1e-3);
        // A track shorter than the minimal thumb: the thumb fills it.
        let tiny = Thumb::new(0., 12., 600., 2400., 0.).unwrap();
        assert_eq!(tiny.len, 12.);
        assert_eq!(tiny.scroll_for(5.), 0.);
    }

    #[test]
    fn thumbs_hold_then_fade() {
        let now = Instant::now();
        assert_eq!(thumb_alpha(false, None, now), 0.);
        assert_eq!(thumb_alpha(true, None, now), 1.);
        assert_eq!(thumb_alpha(false, Some(now), now), 1.);
        let fading = thumb_alpha(false, Some(now), now + HOLD + FADE / 2);
        assert!(fading > 0.4 && fading < 0.6);
        assert_eq!(thumb_alpha(false, Some(now), now + HOLD + FADE), 0.);
    }
}
