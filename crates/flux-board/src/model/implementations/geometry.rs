use std::time::Instant;

use crate::{Freshness, Placement, StretchTarget};

/// Chat width at or above which `Auto` places the board alongside the conversation.
pub const WIDE_CHAT_THRESHOLD: f32 = 800.;

/// Chat width below which the corner thumbnail collapses into a compact pill.
pub const NARROW_THUMBNAIL_THRESHOLD: f32 = 560.;

/// Default floating thumbnail card dimensions in logical pixels.
pub const THUMBNAIL_WIDTH: f32 = 188.;
pub const THUMBNAIL_HEIGHT: f32 = 128.;
pub const THUMBNAIL_FOOTER_HEIGHT: f32 = 30.;

/// Default split fractions matching the prototype (`--bw: 58%`, `--bh: 47%`).
pub const DEFAULT_SIDE_FRACTION: f32 = 0.56;
pub const DEFAULT_TOP_FRACTION: f32 = 0.47;

/// Minimum horizontal drag distance to start a right-swipe fling gesture.
pub const FLING_START_DX: f32 = 7.;

/// Horizontal release threshold to dismiss the thumbnail completely (`Placement::Hidden`).
pub const FLING_DISMISS_DX: f32 = 64.;

pub fn clamp_side_fraction(fraction: f32) -> f32 {
    fraction.clamp(0.34, 0.74)
}

pub fn clamp_top_fraction(fraction: f32) -> f32 {
    fraction.clamp(0.24, 0.76)
}

/// Computes the target placement and split fractions as the user stretches the corner thumbnail
/// from its bottom-left corner, matching `board-hands.js::stretch`.
pub fn stretch_preview(
    chat_width: f32,
    chat_height: f32,
    card_width: f32,
    card_height: f32,
    preferred_open: Placement,
    current_side: f32,
    current_top: f32,
) -> StretchTarget {
    let chat_w = chat_width.max(1.);
    let chat_h = chat_height.max(1.);
    let x = card_width / chat_w;
    let y = card_height / chat_h;
    let middle = match preferred_open {
        Placement::Top => Placement::Top,
        _ => Placement::Side,
    };
    let placement = if card_width < 270. && card_height < 210. {
        Placement::Thumbnail
    } else if x > 0.80 && y > 0.62 {
        Placement::Full
    } else {
        middle
    };
    let side_fraction = if placement == Placement::Side {
        (x + 0.02).clamp(0.38, 0.72)
    } else {
        current_side
    };
    let top_fraction = if placement == Placement::Top {
        (y + 0.03).clamp(0.34, 0.72)
    } else {
        current_top
    };
    StretchTarget {
        placement,
        side_fraction,
        top_fraction,
    }
}

/// Opacity of the floating thumbnail during a rightward swipe-to-dismiss gesture.
pub fn fling_opacity(dx: f32) -> f32 {
    (1. - dx.max(0.) / 260.).clamp(0.25, 1.)
}

pub fn should_dismiss_fling(dx: f32) -> bool {
    dx > FLING_DISMISS_DX
}

/// Classifies the elapsed age since the last board update.
pub fn freshness_at(updated_at: Instant, now: Instant) -> Freshness {
    let secs = now.saturating_duration_since(updated_at).as_secs();
    if secs < 4 {
        Freshness::JustNow
    } else if secs < 60 {
        Freshness::Seconds(secs)
    } else {
        Freshness::Minutes(secs / 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn stretch_transitions_from_thumbnail_to_middle_to_full() {
        let small = stretch_preview(1000., 700., 220., 160., Placement::Side, 0.56, 0.47);
        assert_eq!(small.placement, Placement::Thumbnail);

        let side = stretch_preview(1000., 700., 520., 360., Placement::Side, 0.56, 0.47);
        assert_eq!(side.placement, Placement::Side);
        assert!((side.side_fraction - 0.54).abs() < 0.01);

        let top = stretch_preview(700., 700., 400., 320., Placement::Top, 0.56, 0.47);
        assert_eq!(top.placement, Placement::Top);
        assert!((top.top_fraction - (320. / 700. + 0.03)).abs() < 0.01);

        let full = stretch_preview(1000., 700., 850., 500., Placement::Side, 0.56, 0.47);
        assert_eq!(full.placement, Placement::Full);
    }

    #[test]
    fn fling_thresholds_and_opacity() {
        assert!(!should_dismiss_fling(50.));
        assert!(should_dismiss_fling(65.));
        assert!((fling_opacity(0.) - 1.0).abs() < 0.001);
        assert!((fling_opacity(300.) - 0.25).abs() < 0.001);
    }

    #[test]
    fn freshness_buckets() {
        let now = Instant::now();
        assert_eq!(freshness_at(now, now), Freshness::JustNow);
        assert_eq!(
            freshness_at(now, now + Duration::from_secs(12)),
            Freshness::Seconds(12)
        );
        assert_eq!(
            freshness_at(now, now + Duration::from_secs(125)),
            Freshness::Minutes(2)
        );
    }
}
