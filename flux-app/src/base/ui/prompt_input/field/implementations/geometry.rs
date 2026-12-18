use gpui::{Bounds, Pixels, Point, point, px};

use crate::base::ui::prompt_input::field::{Geometry, Row};

/// A selected line break shows as this much selection past the end of its line.
const NEWLINE_WIDTH: f32 = 5.;

impl Geometry {
    pub(in crate::base::ui::prompt_input::field) fn height(&self) -> Pixels {
        self.line_height * self.rows.len().max(1) as f32
    }

    /// The row the caret at `pos` is on. At a soft wrap the caret is at the start of the next row,
    /// as editors show it.
    fn row_of(&self, pos: usize) -> usize {
        self.rows
            .iter()
            .rposition(|row| row.start <= pos)
            .unwrap_or(0)
    }

    /// The caret's top-left corner for `pos`, in the content.
    pub(in crate::base::ui::prompt_input::field) fn caret(&self, pos: usize) -> Point<Pixels> {
        let index = self.row_of(pos);
        let Some(row) = self.rows.get(index) else {
            return point(px(0.), px(0.));
        };
        let column = pos.clamp(row.start, row.end) - row.start;
        let x = row.xs.get(column).copied().unwrap_or(px(0.));
        point(x, self.line_height * index as f32)
    }

    /// The characters a click on a row can land before: a wrapped row's end is the next row's
    /// start, so a click past it stays before the last character (the space the line wrapped at).
    fn reachable(row: &Row) -> std::ops::RangeInclusive<usize> {
        let last = if row.wraps && row.end > row.start {
            row.end - 1
        } else {
            row.end
        };
        row.start..=last
    }

    /// The character boundary of row `index` closest to `x`.
    fn closest_in_row(&self, index: usize, x: Pixels) -> usize {
        let Some(row) = self.rows.get(index) else {
            return 0;
        };
        Self::reachable(row)
            .min_by(|a, b| {
                let distance = |pos: &usize| (row.xs[pos - row.start] - x).abs();
                distance(a)
                    .partial_cmp(&distance(b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .unwrap_or(row.start)
    }

    /// The position for a point in the content (a click, the IME).
    pub(in crate::base::ui::prompt_input::field) fn index_at(&self, point: Point<Pixels>) -> usize {
        if self.rows.is_empty() {
            return 0;
        }
        let row = if point.y < px(0.) {
            0
        } else {
            ((point.y / self.line_height) as usize).min(self.rows.len() - 1)
        };
        self.closest_in_row(row, point.x)
    }

    /// `rows` rows up (negative) or down from `pos`, at `goal_x`; past the first row — the start of
    /// the text, past the last — its end.
    pub(in crate::base::ui::prompt_input::field) fn vertical(
        &self,
        pos: usize,
        goal_x: Pixels,
        rows: isize,
    ) -> usize {
        let Some(last) = self.rows.last() else {
            return pos;
        };
        let target = self.row_of(pos) as isize + rows;
        if target < 0 {
            return 0;
        }
        if target as usize >= self.rows.len() {
            return last.end;
        }
        self.closest_in_row(target as usize, goal_x)
    }

    /// The rectangles of the selection `from..to`, in the content: a part of every row it covers,
    /// a little past the end of a line whose break it takes.
    pub(in crate::base::ui::prompt_input::field) fn selection_rects(
        &self,
        from: usize,
        to: usize,
    ) -> Vec<Bounds<Pixels>> {
        let mut rects = Vec::new();
        if from >= to {
            return rects;
        }
        for (index, row) in self.rows.iter().enumerate() {
            let a = from.max(row.start);
            let b = to.min(row.end);
            let top = self.line_height * index as f32;
            let mut left = None;
            let mut right = px(0.);
            if a < b {
                left = Some(row.xs[a - row.start]);
                right = row.xs[b - row.start];
            }
            // The line break after the row is selected.
            if row.newline && from <= row.end && to > row.end {
                let end = row.xs[row.end - row.start];
                left = Some(left.unwrap_or(end));
                right = end + px(NEWLINE_WIDTH);
            }
            if let Some(left) = left {
                rects.push(Bounds::from_corners(
                    point(left, top),
                    point(right, top + self.line_height),
                ));
            }
        }
        rects
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line of a monospace font: every character 10 px wide.
    fn row(start: usize, end: usize, newline: bool, wraps: bool) -> Row {
        Row {
            start,
            end,
            xs: (0..=end - start).map(|i| px(10. * i as f32)).collect(),
            newline,
            wraps,
        }
    }

    /// "hello world\nab" wrapped after "hello ": rows "hello " | "world" | "ab".
    fn geometry() -> Geometry {
        Geometry {
            rows: vec![
                row(0, 6, false, true),
                row(6, 11, true, false),
                row(12, 14, false, false),
            ],
            line_height: px(20.),
        }
    }

    #[test]
    fn the_caret_at_a_soft_wrap_starts_the_next_row() {
        let g = geometry();
        assert_eq!(g.caret(0), point(px(0.), px(0.)));
        assert_eq!(g.caret(5), point(px(50.), px(0.)));
        // "w" begins the second row.
        assert_eq!(g.caret(6), point(px(0.), px(20.)));
        // The end of the first logical line, then the second line.
        assert_eq!(g.caret(11), point(px(50.), px(20.)));
        assert_eq!(g.caret(12), point(px(0.), px(40.)));
        assert_eq!(g.caret(14), point(px(20.), px(40.)));
        assert_eq!(g.height(), px(60.));
    }

    #[test]
    fn clicks_find_the_closest_boundary_of_their_row() {
        let g = geometry();
        assert_eq!(g.index_at(point(px(24.), px(5.))), 2);
        assert_eq!(g.index_at(point(px(26.), px(5.))), 3);
        // Past the end of a wrapped row: before the space it wrapped at, not on the next row.
        assert_eq!(g.index_at(point(px(500.), px(5.))), 5);
        // Past the end of a line: its end.
        assert_eq!(g.index_at(point(px(500.), px(25.))), 11);
        // Above and below the text.
        assert_eq!(g.index_at(point(px(15.), px(-30.))), 1);
        assert_eq!(g.index_at(point(px(500.), px(900.))), 14);
    }

    #[test]
    fn up_and_down_move_between_drawn_rows() {
        let g = geometry();
        // From "o" of "world" up to the same x on the first row.
        assert_eq!(g.vertical(10, px(40.), -1), 4);
        // Down from the first row keeps the x.
        assert_eq!(g.vertical(2, px(20.), 1), 8);
        // Down into a shorter row: its end.
        assert_eq!(g.vertical(10, px(40.), 1), 14);
        // Past the first and the last rows: the start and the end of the text.
        assert_eq!(g.vertical(3, px(30.), -1), 0);
        assert_eq!(g.vertical(13, px(10.), 1), 14);
    }

    #[test]
    fn a_selection_covers_its_rows_and_line_breaks() {
        let g = geometry();
        let rects = g.selection_rects(3, 13);
        assert_eq!(rects.len(), 3);
        // "lo " on the first row.
        assert_eq!(
            rects[0],
            Bounds::from_corners(point(px(30.), px(0.)), point(px(60.), px(20.)))
        );
        // "world" and its line break.
        assert_eq!(
            rects[1],
            Bounds::from_corners(
                point(px(0.), px(20.)),
                point(px(50. + NEWLINE_WIDTH), px(40.))
            )
        );
        // "a".
        assert_eq!(
            rects[2],
            Bounds::from_corners(point(px(0.), px(40.)), point(px(10.), px(60.)))
        );
        assert!(g.selection_rects(4, 4).is_empty());
    }

    #[test]
    fn an_empty_line_in_a_selection_shows_its_break() {
        // "a\n\nb": three lines, the middle one empty.
        let g = Geometry {
            rows: vec![
                row(0, 1, true, false),
                row(2, 2, true, false),
                row(3, 4, false, false),
            ],
            line_height: px(20.),
        };
        let rects = g.selection_rects(0, 4);
        assert_eq!(rects.len(), 3);
        assert_eq!(
            rects[1],
            Bounds::from_corners(point(px(0.), px(20.)), point(px(NEWLINE_WIDTH), px(40.)))
        );
    }
}
