use gpui::Pixels;

use crate::editor::ui::element::LineLayout;

impl LineLayout {
    pub fn x_for_column(&self, column: usize) -> Pixels {
        let column = column.min(self.char_to_byte.len() - 1);
        self.shaped.x_for_index(self.char_to_byte[column])
    }

    pub fn column_for_x(&self, x: Pixels) -> usize {
        let byte = self.shaped.closest_index_for_x(x);
        let next = self.char_to_byte.partition_point(|&b| b < byte);
        if next == self.char_to_byte.len() {
            return next - 1;
        }
        // Inside an expanded tab, snap to the nearest edge.
        if next > 0 && self.char_to_byte[next] != byte {
            let prev = next - 1;
            if byte - self.char_to_byte[prev] < self.char_to_byte[next] - byte {
                return prev;
            }
        }
        next
    }
}
