use crate::model::wrap::{Anchor, WrapMap};
use flux_base::theme;

impl Anchor {
    pub fn of(wrap: &WrapMap, offset: f32) -> Self {
        let lh = theme::line_height();
        let offset = offset.max(0.);
        let row = (offset / lh).floor() as usize;
        let line = wrap.line_at_top(row);
        Self {
            line,
            into: row.saturating_sub(wrap.line_to_row(line)),
            fraction: offset - row as f32 * lh,
        }
    }

    pub fn offset(&self, wrap: &WrapMap) -> f32 {
        let rows = wrap.line_rows(self.line).max(1);
        let row = wrap.line_to_row(self.line) + self.into.min(rows - 1);
        row as f32 * theme::line_height() + self.fraction
    }
}
