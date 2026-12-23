use std::ops::Range;

use crate::ui::merge::Band;
use flux_base::theme;

impl Band {
    pub(in crate::ui::merge) fn new(
        left: &Range<u32>,
        left_scroll: f32,
        right: &Range<u32>,
        right_scroll: f32,
    ) -> Self {
        let lh = theme::line_height();
        Self {
            left_top: left.start as f32 * lh - left_scroll,
            left_bottom: left.end as f32 * lh - left_scroll,
            right_top: right.start as f32 * lh - right_scroll,
            right_bottom: right.end as f32 * lh - right_scroll,
        }
    }

    pub(in crate::ui::merge) fn visible(&self, height: f32) -> bool {
        self.left_bottom.max(self.right_bottom) >= 0. && self.left_top.min(self.right_top) <= height
    }
}
