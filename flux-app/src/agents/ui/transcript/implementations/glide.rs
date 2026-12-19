use std::time::Instant;

use crate::agents::ui::transcript::{Glide, GlideTo};
use crate::base::motion;

impl Glide {
    /// A glide over the way from the view's top at `from` to `target` (pixels down the list), at
    /// most `limit` of it; `None` if there is nowhere to go.
    pub(in crate::agents::ui::transcript) fn new(
        to: GlideTo,
        from: f32,
        target: f32,
        limit: f32,
        now: Instant,
    ) -> Option<Self> {
        let limit = limit.max(0.);
        let short = (target - from).clamp(-limit, limit);
        (short.abs() >= 0.5).then_some(Self {
            to,
            short,
            since: now,
        })
    }

    /// How far short of the target the view is at `now`, and whether the glide has ended (at once
    /// with animations off).
    pub(in crate::agents::ui::transcript) fn left(&self, now: Instant) -> (f32, bool) {
        let (t, done) = motion::SCROLL.at(now.saturating_duration_since(self.since));
        if done {
            (0., true)
        } else {
            (self.short * (1. - t), false)
        }
    }
}
