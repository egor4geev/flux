use flux_term::{GridPoint, Side};
use gpui::{Bounds, Pixels, Point, point, size};

use crate::terminal::ui::element::TerminalLayout;

impl TerminalLayout {
    /// The grid point under a window point and the half of the cell it falls on. Points outside the
    /// grid go to the nearest cell (dragging a selection past the edge).
    pub fn grid_point(&self, position: Point<Pixels>) -> (GridPoint, Side) {
        let x = (position.x - self.origin.x) / self.cell_width;
        let (row, column) = self.viewport_cell(position);
        let side = if x - column as f32 >= 0.5 {
            Side::Right
        } else {
            Side::Left
        };
        let line = row as i32 - self.display_offset as i32;
        (GridPoint::new(line, column), side)
    }

    /// The viewport cell (row, column) under a window point, clamped to the grid: mouse reports
    /// address cells of the screen, not of the scrollback.
    pub fn viewport_cell(&self, position: Point<Pixels>) -> (usize, usize) {
        let x = (position.x - self.origin.x) / self.cell_width;
        let y = (position.y - self.origin.y) / self.line_height;
        let column = (x.max(0.) as usize).min(self.columns.saturating_sub(1));
        let row = (y.max(0.) as usize).min(self.rows.saturating_sub(1));
        (row, column)
    }

    /// How many rows above (negative) or below (positive) the grid a window point is; 0 inside.
    /// Dragging a selection past an edge scrolls that fast.
    pub fn rows_outside(&self, position: Point<Pixels>) -> i32 {
        let top = self.origin.y;
        let bottom = top + self.line_height * self.rows as f32;
        if position.y < top {
            -(((top - position.y) / self.line_height).floor() as i32 + 1)
        } else if position.y >= bottom {
            ((position.y - bottom) / self.line_height).floor() as i32 + 1
        } else {
            0
        }
    }

    /// The rectangle of `width` cells starting at a viewport cell.
    pub fn cell_bounds(&self, row: usize, column: usize, width: usize) -> Bounds<Pixels> {
        Bounds::new(
            point(
                self.origin.x + self.cell_width * column as f32,
                self.origin.y + self.line_height * row as f32,
            ),
            size(self.cell_width * width as f32, self.line_height),
        )
    }

    /// The cursor cell: the IME puts its candidate window there.
    pub fn cursor_bounds(&self) -> Option<Bounds<Pixels>> {
        let (row, column) = self.cursor?;
        Some(self.cell_bounds(row, column, 1))
    }
}
