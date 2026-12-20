use std::time::Instant;

use gpui::Window;

use crate::base::model::motion::{EXIT, running};
use crate::base::ui::motion::{Leaving, animate};

impl<T> Leaving<T> {
    pub fn new(value: T) -> Self {
        Self {
            value,
            since: Instant::now(),
        }
    }

    /// How far the exit has come, 0 → 1, asking for the next frame until it ends.
    pub fn progress(&self, window: &Window) -> f32 {
        animate(self.since, EXIT, window)
    }

    /// The exit has ended (or animations are off): drop it.
    pub fn done(&self) -> bool {
        !running(self.since, EXIT)
    }
}
