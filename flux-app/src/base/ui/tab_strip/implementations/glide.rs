use std::time::Instant;

use gpui::Window;

use crate::base::motion::{self, Animatable};
use crate::base::ui::tab_strip::Glide;

impl<T: Animatable> Glide<T> {
    pub(in crate::base::ui::tab_strip) fn new(target: T) -> Self {
        Self {
            from: target,
            to: target,
            since: Instant::now(),
        }
    }

    /// The value now, and whether the glide is over.
    fn value(&self) -> (T, bool) {
        let (t, done) = motion::SMOOTH.at(self.since.elapsed());
        if done || self.from == self.to {
            (self.to, true)
        } else {
            (T::lerp(self.from, self.to, t), false)
        }
    }

    /// Glides on to `target` from where it is (a new target), asking for frames until it is there.
    pub(in crate::base::ui::tab_strip) fn toward(&mut self, target: T, window: &Window) -> T {
        if self.to != target {
            *self = Self {
                from: self.value().0,
                to: target,
                since: Instant::now(),
            };
        }
        let (value, done) = self.value();
        if !done {
            window.request_animation_frame();
        }
        value
    }
}
