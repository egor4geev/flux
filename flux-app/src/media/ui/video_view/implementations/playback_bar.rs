use std::time::Duration;

use gpui::{Bounds, Pixels};

/// Where `x` falls on a bar: a share of its width.
pub(in crate::media::ui::video_view) fn share_at(
    bounds: Option<Bounds<Pixels>>,
    x: Pixels,
) -> Option<f32> {
    let bounds = bounds?;
    let width = f32::from(bounds.size.width);
    (width > 0.).then(|| (f32::from(x - bounds.origin.x) / width).clamp(0., 1.))
}

/// "0:31", "1:24".
pub(in crate::media::ui::video_view) fn clock(time: Duration) -> String {
    let seconds = time.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
