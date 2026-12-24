use gpui::prelude::*;
use gpui::{Div, px};

use crate::ui::markdown::ColumnFit;

impl ColumnFit {
    /// The column's least width: its longest word (`char_width` is about how wide a character of
    /// the table's text is) and the cell's padding and line (`inset`).
    pub(in crate::ui::markdown) fn least(self, char_width: f32, inset: f32) -> f32 {
        self.word as f32 * char_width + inset
    }

    /// `cell` taking its column's part of a row ([`Self::least`], then a share of the room left).
    pub(in crate::ui::markdown) fn sized(self, cell: Div, char_width: f32, inset: f32) -> Div {
        let mut cell = cell
            .flex_basis(px(self.least(char_width, inset)))
            .flex_shrink()
            .min_w_0();
        cell.style().flex_grow = Some(self.cell.saturating_sub(self.word).max(1) as f32);
        cell
    }
}
