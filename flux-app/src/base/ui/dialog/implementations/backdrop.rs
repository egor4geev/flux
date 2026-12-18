use std::time::Instant;

use crate::base::motion;
use crate::base::ui::dialog::Backdrop;

impl Backdrop {
    pub(in crate::base::ui::dialog) fn value(&self) -> f32 {
        motion::lerp(
            self.from,
            self.to,
            motion::progress(self.since, motion::FADE),
        )
    }

    pub(in crate::base::ui::dialog) fn set(&mut self, to: f32) {
        if self.to != to {
            *self = Backdrop {
                from: self.value(),
                to,
                since: Instant::now(),
            };
        }
    }
}
