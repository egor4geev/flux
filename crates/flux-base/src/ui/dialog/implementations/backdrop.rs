use std::time::Instant;

use crate::motion;
use crate::ui::dialog::Backdrop;

impl Backdrop {
    pub(in crate::ui::dialog) fn value(&self) -> f32 {
        motion::lerp(
            self.from,
            self.to,
            motion::progress(self.since, motion::FADE),
        )
    }

    pub(in crate::ui::dialog) fn set(&mut self, to: f32) {
        if self.to != to {
            *self = Backdrop {
                from: self.value(),
                to,
                since: Instant::now(),
            };
        }
    }
}
