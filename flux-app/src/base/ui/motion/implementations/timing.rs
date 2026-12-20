//! Driving a curve from the window's animation frames.

use std::time::Instant;

use gpui::Window;

use crate::base::model::motion::Curve;

/// [`progress`](crate::base::model::motion::progress), asking for the next frame while the animation runs — call it in render.
pub fn animate(since: Instant, curve: Curve, window: &Window) -> f32 {
    let (value, done) = curve.at(since.elapsed());
    if !done {
        window.request_animation_frame();
    }
    value
}
