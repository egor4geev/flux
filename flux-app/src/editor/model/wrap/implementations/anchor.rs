use crate::base::theme;
use crate::editor::model::wrap::{Anchor, WrapMap};

impl Anchor {
    pub(crate) fn of(wrap: &WrapMap, offset: f32) -> Self {
        let lh = theme::LINE_HEIGHT;
        let offset = offset.max(0.);
        let row = (offset / lh).floor() as usize;
        let line = wrap.row_to_line(row);
        Self {
            line,
            into: row.saturating_sub(wrap.line_to_row(line)),
            fraction: offset - row as f32 * lh,
        }
    }

    pub(crate) fn offset(&self, wrap: &WrapMap) -> f32 {
        let rows = wrap.line_rows(self.line);
        let row = wrap.line_to_row(self.line) + self.into.min(rows - 1);
        row as f32 * theme::LINE_HEIGHT + self.fraction
    }
}
