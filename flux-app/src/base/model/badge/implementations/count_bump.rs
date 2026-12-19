//! A count that grew bumps: the spring, its style over time, the wrapper of an element.

use std::time::Instant;

use gpui::{ElementId, IntoElement, Styled, Window};

use crate::base::model::badge::Bumped;
use crate::base::motion;

/// A count that grew starts this much larger (`1 + BUMP`) and springs back.
pub const BUMP: f32 = 0.45;

/// How far the bump that started at `since` has come (`motion::BOUNCE`, 0 → 1, overshooting),
/// asking for the next frame while it runs; 1 when there is none.
pub fn progress(since: Option<Instant>, window: &Window) -> f32 {
    since.map_or(1., |since| motion::animate(since, motion::BOUNCE, window))
}

/// A count at `value` of its bump ([`progress`]): larger, springing back to its size around its
/// middle. As the bell always had it, the spring's overshoot doesn't shrink the count below its
/// size.
pub fn bump_style<E: Styled>(element: E, value: f32) -> E {
    if value >= 1. {
        return element;
    }
    element
        .transform_scale(1. + BUMP * (1. - value))
        .transform_origin(0.5, 0.5)
}

/// `element` showing `count`, bumping whenever the count grows. `id` keeps the count between
/// frames (unique among its siblings; a stateful parent's id scopes it).
pub fn bump<E>(id: impl Into<ElementId>, count: usize, element: E) -> Bumped<E>
where
    E: Styled + IntoElement + 'static,
{
    Bumped {
        id: id.into(),
        count,
        element: Some(element),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::model::badge::Bump;

    #[test]
    fn the_first_count_and_a_smaller_one_dont_bump() {
        let mut bump = Bump::default();
        assert!(bump.track(3, motion::BOUNCE).is_none(), "the first frame");
        assert!(bump.track(3, motion::BOUNCE).is_none(), "the same count");
        assert!(bump.track(1, motion::BOUNCE).is_none(), "fewer");
    }

    #[test]
    fn a_count_that_grew_bumps_until_the_spring_settles() {
        let mut bump = Bump::default();
        bump.track(0, motion::BOUNCE);
        let since = bump.track(2, motion::BOUNCE);
        // Motion may be off where the tests run (macOS's "Reduce motion"): then nothing bumps.
        if motion::enabled() {
            assert!(since.is_some());
            assert_eq!(
                bump.track(2, motion::BOUNCE),
                since,
                "the same bump goes on"
            );
        } else {
            assert!(since.is_none());
        }
    }
}
