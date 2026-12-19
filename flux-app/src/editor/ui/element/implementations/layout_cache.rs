use flux_core::Rope;
use flux_core::text::{line_len, line_start};
use gpui::{Bounds, Pixels, Point, point, px, size};

use crate::base::theme;
use crate::editor::ui::element::{LayoutCache, LineRows, Segment};

impl LayoutCache {
    /// The top of display row `row`.
    pub fn row_top(&self, row: usize) -> Pixels {
        self.origin.y + self.line_height * row as f32
    }

    pub(in crate::editor::ui::element) fn line_rows(&self, line: usize) -> Option<&LineRows> {
        self.lines.get(line.checked_sub(self.first_line)?)
    }

    /// The top of `line`'s first row. A line off screen gets a top past the screen's edge on its
    /// side, counting a row per line between: enough for what spans to it (a Git change).
    pub fn line_top(&self, line: usize) -> Pixels {
        if let Some(rows) = self.line_rows(line) {
            return self.row_top(rows.row);
        }
        let lh = self.line_height;
        match (self.lines.first(), self.lines.last()) {
            (Some(first), _) if line < self.first_line => {
                self.row_top(first.row) - lh * (self.first_line - line) as f32
            }
            (_, Some(last)) if line > self.first_line => {
                let last_line = self.first_line + self.lines.len() - 1;
                self.row_top(last.row + last.count) + lh * (line - last_line - 1) as f32
            }
            _ => self.row_top(self.first_row),
        }
    }

    /// The bottom of `line`'s last row.
    pub fn line_bottom(&self, line: usize) -> Pixels {
        match self.line_rows(line) {
            Some(rows) => self.row_top(rows.row + rows.count),
            None => self.line_top(line) + self.line_height,
        }
    }

    /// The rows that fit on screen.
    pub fn visible_lines(&self) -> usize {
        (self.text_bounds.size.height / self.line_height)
            .floor()
            .max(1.) as usize
    }

    /// The row on screen the caret at `pos` is on (its index in `rows`); `None` off screen. At a
    /// soft wrap the caret is at the start of the next row.
    pub fn caret_row(&self, text: &Rope, pos: usize) -> Option<usize> {
        let pos = pos.min(text.len_chars());
        let line = text.char_to_line(pos);
        let column = pos - line_start(text, line);
        let rows = self.line_rows(line)?;
        let shown = &self.rows[rows.first..rows.first + rows.shown];
        let index = shown
            .partition_point(|row| row.start <= column)
            .checked_sub(1)?;
        let row = &shown[index];
        // Past this row: on a row below the screen.
        if row.wraps && column >= row.end {
            return None;
        }
        Some(rows.first + index)
    }

    /// Where the caret at `pos` is: the left edge of its character and the top of its row, in
    /// window coordinates.
    pub fn caret_point(&self, text: &Rope, pos: usize) -> Option<Point<Pixels>> {
        let index = self.caret_row(text, pos)?;
        let row = &self.rows[index];
        let column = pos.min(text.len_chars()) - line_start(text, row.line);
        Some(point(
            self.origin.x + row.x_for_column(column),
            self.row_top(self.first_row + index),
        ))
    }

    /// The row on screen at window `y` (its index in `rows`).
    pub fn row_at_y(&self, y: Pixels) -> Option<usize> {
        let row = ((y - self.origin.y) / self.line_height).floor();
        if row < 0. {
            return None;
        }
        (row as usize)
            .checked_sub(self.first_row)
            .filter(|&index| index < self.rows.len())
    }

    /// The line of the row on screen at window `y`.
    pub fn line_at_y(&self, y: Pixels) -> Option<usize> {
        self.row_at_y(y).map(|index| self.rows[index].line)
    }

    /// The text position under a screen point.
    pub fn position_for_point(&self, text: &Rope, p: Point<Pixels>) -> usize {
        let x = p.x - self.origin.x;
        if let Some(index) = self.row_at_y(p.y) {
            let row = &self.rows[index];
            return line_start(text, row.line) + row.column_for_x(x);
        }
        let row = ((p.y - self.origin.y) / self.line_height).floor();
        let last_line = text.len_lines() - 1;
        // Above the screen (the selection is being dragged past the edge): the start of the line
        // there, counting a row per line above the first one.
        if row < self.first_row as f32 {
            let Some(first) = self.lines.first() else {
                return 0;
            };
            if row >= first.row as f32 {
                return line_start(text, self.first_line);
            }
            let above = (first.row as f32 - row).ceil() as usize;
            return line_start(text, self.first_line.saturating_sub(above));
        }
        // Below the rows on screen. Under the end of the text: on its last row, as a click there.
        let (Some(last), Some(last_row)) = (self.lines.last(), self.rows.last()) else {
            return text.len_chars();
        };
        let lines_end = self.first_line + self.lines.len() - 1;
        if lines_end == last_line && !last_row.wraps && last_row.line == last_line {
            return line_start(text, last_line) + last_row.column_for_x(x);
        }
        // Otherwise the end of the line there.
        let end_row = (last.row + last.count) as f32;
        let line = if row < end_row {
            lines_end
        } else {
            (lines_end + 1 + (row - end_row) as usize).min(last_line)
        };
        line_start(text, line) + line_len(text, line)
    }

    /// The rectangle of the character at `pos`, if it is on screen.
    pub fn bounds_for_position(&self, text: &Rope, pos: usize) -> Option<Bounds<Pixels>> {
        let origin = self.caret_point(text, pos)?;
        Some(Bounds::new(
            origin,
            size(px(theme::FONT_SIZE * 0.6), self.line_height),
        ))
    }

    /// The character under a point of the window (the mouse resting there): over a row's text, not
    /// past its end.
    pub fn char_at_point(&self, text: &Rope, p: Point<Pixels>) -> Option<usize> {
        if !self.text_bounds.contains(&p) {
            return None;
        }
        let row = &self.rows[self.row_at_y(p.y)?];
        let x = p.x - self.origin.x - row.x;
        if x < px(0.) {
            return None;
        }
        let byte = row.shaped.index_for_x(x)?;
        let local = row
            .char_to_byte
            .partition_point(|&b| b <= byte)
            .checked_sub(1)?;
        let column = row.start + local;
        (column < row.end).then(|| line_start(text, row.line) + column)
    }

    /// The parts of the text `from..to` on the rows on screen, in window coordinates. A range that
    /// goes past a line's end gets `tail` more after the line's text: the line break selected. A
    /// part that would be empty is left out.
    pub fn segments(&self, text: &Rope, from: usize, to: usize, tail: Pixels) -> Vec<Segment> {
        let mut segments = Vec::new();
        if self.lines.is_empty() {
            return segments;
        }
        let len = text.len_chars();
        let (from, to) = (from.min(len), to.min(len));
        let from_line = text.char_to_line(from);
        let to_line = text.char_to_line(to);
        let lines_end = self.first_line + self.lines.len() - 1;
        for line in from_line.max(self.first_line)..=to_line.min(lines_end) {
            let start = line_start(text, line);
            let Some(rows) = self.line_rows(line) else {
                continue;
            };
            for index in rows.first..rows.first + rows.shown {
                let row = &self.rows[index];
                let (row_from, row_to) = (start + row.start, start + row.end);
                // Ends before the row, or starts after it (a wrapped row's end is the next row's
                // start).
                if to <= row_from || from > row_to || (from == row_to && row.wraps) {
                    continue;
                }
                let left = if from >= row_from {
                    row.x_for_column(from - start)
                } else {
                    row.x
                };
                let right = if to <= row_to {
                    row.x_for_column(to - start)
                } else if row.wraps {
                    row.right()
                } else {
                    row.right() + tail
                };
                if right <= left {
                    continue;
                }
                segments.push(Segment {
                    top: self.row_top(self.first_row + index),
                    left: self.origin.x + left,
                    right: self.origin.x + right,
                });
            }
        }
        segments
    }
}
