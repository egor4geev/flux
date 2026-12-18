use gpui::Pixels;

use crate::editor::ui::element::RowLayout;

impl RowLayout {
    /// The x of the caret at `column` of the line (clamped to the row), from `origin.x`.
    pub fn x_for_column(&self, column: usize) -> Pixels {
        let local =
            (column.clamp(self.start, self.end) - self.start).min(self.char_to_byte.len() - 1);
        self.x + self.shaped.x_for_index(self.char_to_byte[local])
    }

    /// The right edge of the row's text, from `origin.x`.
    pub fn right(&self) -> Pixels {
        self.x + self.shaped.width
    }

    /// The column of the line closest to `x` (from `origin.x`) on this row. A wrapped row's end is
    /// the next row's start: the caret stays before its last character.
    pub fn column_for_x(&self, x: Pixels) -> usize {
        let byte = self.shaped.closest_index_for_x(x - self.x);
        let next = self.char_to_byte.partition_point(|&b| b < byte);
        let local = if next == self.char_to_byte.len() {
            next - 1
        } else if next > 0 && self.char_to_byte[next] != byte {
            // Inside an expanded tab, snap to the nearest edge.
            let prev = next - 1;
            if byte - self.char_to_byte[prev] < self.char_to_byte[next] - byte {
                prev
            } else {
                next
            }
        } else {
            next
        };
        let column = self.start + local;
        if self.wraps && self.end > self.start {
            column.min(self.end - 1)
        } else {
            column
        }
    }
}
