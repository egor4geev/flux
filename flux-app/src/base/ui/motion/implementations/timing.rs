//! Time: the progress of a curve, animating a value, a running animation, staggering.

use std::time::{Duration, Instant};

use gpui::Window;

use crate::base::ui::motion::Curve;

pub(in crate::base::ui::motion) fn ease_out_cubic(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}

/// `a` → `b` at `t` (which may overshoot 0..1).
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

// --- Driven by a model's timestamps ---

/// How far an animation that started at `since` has come, 0 → 1 (1 when done or off). For things
/// a model keeps the time of — a card that came in, a folder just opened — so a list that
/// recycles its rows doesn't replay it.
pub fn progress(since: Instant, curve: Curve) -> f32 {
    curve.at(since.elapsed()).0
}

/// [`progress`], asking for the next frame while the animation runs — call it in render.
pub fn animate(since: Instant, curve: Curve, window: &Window) -> f32 {
    let (value, done) = curve.at(since.elapsed());
    if !done {
        window.request_animation_frame();
    }
    value
}

/// Whether an animation that started at `since` still runs.
pub fn running(since: Instant, curve: Curve) -> bool {
    !curve.at(since.elapsed()).1
}

/// The delay of the `index`th item of a list appearing one after another, `step` apart, at most
/// `cap` items' worth (a long list mustn't keep the last rows waiting).
pub fn stagger(index: usize, step: Duration, cap: usize) -> Duration {
    step * index.min(cap) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staggering_is_capped() {
        let step = Duration::from_millis(30);
        assert_eq!(stagger(2, step, 8), Duration::from_millis(60));
        assert_eq!(stagger(40, step, 8), Duration::from_millis(240));
    }
}
