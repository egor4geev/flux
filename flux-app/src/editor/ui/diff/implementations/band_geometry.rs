use flux_git::Hunk;

use crate::base::theme;
use crate::editor::ui::diff::{BandGeometry, DIVIDER_BUTTON};

impl BandGeometry {
    pub(in crate::editor::ui::diff) fn new(
        hunk: &Hunk,
        left_scroll: f32,
        right_scroll: f32,
    ) -> Self {
        let lh = theme::LINE_HEIGHT;
        Self {
            left_top: hunk.old.start as f32 * lh - left_scroll,
            left_bottom: hunk.old.end as f32 * lh - left_scroll,
            right_top: hunk.new.start as f32 * lh - right_scroll,
            right_bottom: hunk.new.end as f32 * lh - right_scroll,
        }
    }

    pub(in crate::editor::ui::diff) fn visible(&self, height: f32) -> bool {
        self.left_bottom.max(self.right_bottom) >= 0. && self.left_top.min(self.right_top) <= height
    }

    /// The top of a button: at the block's first line on that side, or centered on its boundary
    /// when the side has no lines of the block.
    pub(in crate::editor::ui::diff) fn button_top(&self, left: bool) -> f32 {
        let (top, bottom) = if left {
            (self.left_top, self.left_bottom)
        } else {
            (self.right_top, self.right_bottom)
        };
        let lh = theme::LINE_HEIGHT;
        if bottom > top {
            top + (lh - DIVIDER_BUTTON) / 2.
        } else {
            top - DIVIDER_BUTTON / 2.
        }
    }
}
