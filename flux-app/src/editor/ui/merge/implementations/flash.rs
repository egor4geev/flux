use std::time::{Duration, Instant};

use gpui::Window;

use crate::base::motion;
use crate::editor::ui::merge::Flash;

/// How long the lines a decision brought stay tinted before the tint fades.
pub(in crate::editor::ui::merge) const FLASH_HOLD: Duration = Duration::from_millis(600);

impl Flash {
    /// How far the block's colors have glided, 0 → 1, asking for frames while they do.
    pub(in crate::editor::ui::merge) fn glide(&self, window: &Window) -> f32 {
        motion::animate(self.since, motion::FADE, window)
    }

    /// How strong the tint of the brought lines is now, 1 → 0: it holds, then fades, asking for
    /// frames only while it fades.
    pub(in crate::editor::ui::merge) fn tint(&self, window: &Window) -> f32 {
        let start = self.since + FLASH_HOLD;
        if Instant::now() < start {
            return 1.;
        }
        1. - motion::animate(start, motion::FADE, window)
    }

    pub(in crate::editor::ui::merge) fn done(&self) -> bool {
        !motion::running(self.since + FLASH_HOLD, motion::FADE)
    }
}
