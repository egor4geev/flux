use flux_core::Rope;
use flux_core::text::{line_len, line_start};
use gpui::{Bounds, Pixels, Point, point, px, size};

use crate::ui::element::{LayoutCache, LineRows, Segment};
use flux_base::theme;

impl LayoutCache {
    /// The top of display row `row`.
    pub fn row_top(&self, row: usize) -> Pixels {
        self.origin.y + self.line_height * row as f32
    }

    pub(in crate::ui::element) fn line_rows(&self, line: usize) -> Option<&LineRows> {
        let index = self.lines.binary_search_by_key(&line, |rows| rows.line);
        index.ok().map(|index| &self.lines[index])
    }

    /// The lines with rows on screen.
    pub fn shown_lines(&self) -> impl Iterator<Item = usize> + '_ {
        self.lines.iter().map(|rows| rows.line)
    }

    /// The top of `line`'s first row. A line off screen gets a top past the screen's edge on its
    /// side, counting a row per line between: enough for what spans to it (a Git change). A hidden
    /// line is where the next one shown is.
    pub fn line_top(&self, line: usize) -> Pixels {
        let index = self.lines.partition_point(|rows| rows.line < line);
        let lh = self.line_height;
        match (self.lines.get(index), self.lines.last()) {
            (Some(rows), _) if index > 0 || rows.line == line => self.row_top(rows.row),
            (Some(first), _) => self.row_top(first.row) - lh * (first.line - line) as f32,
            (None, Some(last)) => {
                self.row_top(last.row + last.count) + lh * (line - last.line - 1) as f32
            }
            (None, None) => self.row_top(self.first_row),
        }
    }

    /// The bottom of `line`'s last row.
    pub fn line_bottom(&self, line: usize) -> Pixels {
        match self.line_rows(line) {
            Some(rows) => self.row_top(rows.row + rows.count),
            None => self.line_top(line) + self.line_height,
        }
    }

    /// The bottom of the lines before `end`: where they end, not where `end` starts, as a host may
    /// keep empty rows between them.
    pub fn bottom_before(&self, end: usize) -> Pixels {
        match end.checked_sub(1) {
            Some(last) => self.line_bottom(last),
            None => self.line_top(end),
        }
    }

    /// The width of the widest row on screen.
    pub fn widest(&self) -> f32 {
        let widths = self.rows.iter().map(|row| f32::from(row.right()));
        widths.fold(0., f32::max)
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
            self.row_top(row.row),
        ))
    }

    /// The row of text on screen at window `y` (its index in `rows`).
    pub fn row_at_y(&self, y: Pixels) -> Option<usize> {
        let row = ((y - self.origin.y) / self.line_height).floor();
        if row < 0. {
            return None;
        }
        self.rows
            .binary_search_by_key(&(row as usize), |shown| shown.row)
            .ok()
    }

    /// The line of the row on screen at window `y`.
    pub fn line_at_y(&self, y: Pixels) -> Option<usize> {
        self.row_at_y(y).map(|index| self.rows[index].line)
    }

    /// The text position under a screen point.
    pub fn position_for_point(&self, text: &Rope, p: Point<Pixels>) -> usize {
        let x = p.x - self.origin.x;
        let row = ((p.y - self.origin.y) / self.line_height).floor();
        // On an empty row a host keeps among the text: the row of text below it.
        let below = self.rows.partition_point(|shown| (shown.row as f32) < row);
        if let Some(shown) = self.rows.get(below)
            && (below > 0 || shown.row as f32 == row || row >= self.first_row as f32)
        {
            return line_start(text, shown.line) + shown.column_for_x(x);
        }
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
        // Below the rows on screen. Under the end of the text, and on the empty rows a host keeps at
        // the bottom of the screen: on the last row, as a click there.
        let (Some(last), Some(last_row)) = (self.lines.last(), self.rows.last()) else {
            return text.len_chars();
        };
        let lines_end = last.line;
        let text_ends = lines_end == last_line && !last_row.wraps && last_row.line == last_line;
        if text_ends || p.y < self.text_bounds.bottom() {
            return line_start(text, last_row.line) + last_row.column_for_x(x);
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
            size(px(theme::font_size() * 0.6), self.line_height),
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
        let first = self.lines.partition_point(|rows| rows.line < from_line);
        for rows in &self.lines[first..] {
            if rows.line > to_line {
                break;
            }
            let start = line_start(text, rows.line);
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
                    top: self.row_top(row.row),
                    left: self.origin.x + left,
                    right: self.origin.x + right,
                });
            }
        }
        segments
    }
}
