use crate::model::wrap::{Gap, Gaps, PlacedGap};

impl Gaps {
    /// Puts the gaps over the rows of the text: `start_of` — the first row of a line without them
    /// (for the line past the last one, the number of rows).
    pub(in crate::model::wrap) fn place(&mut self, start_of: impl Fn(usize) -> usize) {
        self.placed.clear();
        let mut shift = 0;
        for gap in self.list.iter() {
            let start = start_of(gap.line);
            let hidden = start_of(gap.line + gap.hides) - start;
            let row = start.saturating_add_signed(shift);
            shift += gap.rows as isize - hidden as isize;
            self.placed.push(PlacedGap { row, shift });
        }
    }

    /// The last gap that starts at `line` or before it, and where it is.
    pub(in crate::model::wrap) fn at_line(&self, line: usize) -> Option<(&Gap, PlacedGap)> {
        let index = self.list.partition_point(|gap| gap.line <= line);
        self.get(index.checked_sub(1)?)
    }

    /// The last gap whose place is at `row` or above it.
    pub(in crate::model::wrap) fn at_row(&self, row: usize) -> Option<(&Gap, PlacedGap)> {
        let index = self.placed.partition_point(|placed| placed.row <= row);
        self.get(index.checked_sub(1)?)
    }

    fn get(&self, index: usize) -> Option<(&Gap, PlacedGap)> {
        Some((self.list.get(index)?, *self.placed.get(index)?))
    }

    /// The gap whose empty rows `row` is one of.
    pub(in crate::model::wrap) fn over(&self, row: usize) -> Option<(&Gap, PlacedGap)> {
        self.at_row(row)
            .filter(|(gap, placed)| row < placed.row + gap.rows)
    }

    /// How far the text's end is moved.
    pub(in crate::model::wrap) fn total_shift(&self) -> isize {
        self.placed.last().map_or(0, |placed| placed.shift)
    }

    /// The gaps with their first rows, from `rows.start` to `rows.end`.
    pub fn in_rows(
        &self,
        rows: std::ops::Range<usize>,
    ) -> impl Iterator<Item = (&Gap, usize)> + '_ {
        self.list
            .iter()
            .zip(&self.placed)
            .map(|(gap, placed)| (gap, placed.row))
            .skip_while(move |(gap, row)| row + gap.rows <= rows.start)
            .take_while(move |(_, row)| *row < rows.end)
    }
}

#[cfg(test)]
mod tests {
    use flux_core::Rope;
    use flux_core::movement::Direction;

    use crate::model::wrap::{Gap, WrapMap};

    fn gap(line: usize, hides: usize, rows: usize) -> Gap {
        Gap {
            line,
            hides,
            rows,
            fill: None,
        }
    }

    /// Ten lines: 2–6 folded into one row, three empty rows before 8, two after the text.
    fn map() -> WrapMap {
        let mut map = WrapMap::default();
        map.reset(&Rope::from_str("0\n1\n2\n3\n4\n5\n6\n7\n8\n9"));
        assert!(map.set_gaps([gap(2, 5, 1), gap(8, 0, 3), gap(10, 0, 2)].into()));
        map
    }

    #[test]
    fn hidden_lines_take_no_rows_and_empty_rows_push_the_text_down() {
        let map = map();
        assert_eq!(map.row_count(), 11);
        let rows: Vec<usize> = (0..10).map(|line| map.line_to_row(line)).collect();
        assert_eq!(rows, [0, 1, 2, 2, 2, 2, 2, 3, 7, 8]);
        let lines: Vec<usize> = (0..11).map(|row| map.row_to_line(row)).collect();
        assert_eq!(lines, [0, 1, 7, 7, 8, 8, 8, 8, 9, 9, 9]);
        assert!(!map.hides(1) && map.hides(2) && map.hides(6) && !map.hides(7));
        assert_eq!((map.line_rows(3), map.line_rows(8)), (0, 1));
        assert_eq!(map.shown_runs(0..10), [0..2, 7..10]);
        assert_eq!(map.shown_runs(3..8).first(), Some(&(7..8)));
        assert_eq!(map.shown_runs(3..8).len(), 1);
        let places: Vec<usize> = map.gaps().in_rows(0..11).map(|(_, row)| row).collect();
        assert_eq!(places, [2, 4, 9]);
        // A gap with a row on screen is there, however far above it starts.
        assert_eq!(map.gaps().in_rows(6..9).count(), 1);
    }

    #[test]
    fn the_caret_passes_over_what_is_not_text() {
        let map = map();
        let moved = |line, dir, count| map.lines_by_rows(line, dir, count);
        use Direction::{Backward, Forward};
        assert_eq!(moved(1, Forward, 1), 6);
        assert_eq!(moved(7, Backward, 1), 6);
        assert_eq!(moved(7, Forward, 1), 1);
        assert_eq!(moved(8, Backward, 1), 1);
        assert_eq!(moved(9, Backward, 8), 9);
        // The ends: on to the next line, if there is one.
        assert_eq!(moved(9, Forward, 1), 1);
        assert_eq!(moved(0, Backward, 1), 1);
    }

    #[test]
    fn a_fold_at_an_end_keeps_the_caret_in_the_text() {
        let mut map = WrapMap::default();
        map.reset(&Rope::from_str("0\n1\n2\n3"));
        map.set_gaps([gap(0, 2, 1), gap(3, 1, 1)].into());
        assert_eq!(map.row_count(), 3);
        assert_eq!(map.row_to_line(0), 2);
        assert_eq!(map.row_to_line(2), 2);
        // Both ways the caret goes into the fold: the host opens it.
        assert_eq!(map.lines_by_rows(2, Direction::Forward, 1), 1);
        assert_eq!(map.lines_by_rows(2, Direction::Backward, 1), 1);
    }

    #[test]
    fn the_same_gaps_change_nothing_and_none_are_the_text_alone() {
        let mut map = map();
        assert!(!map.set_gaps([gap(2, 5, 1), gap(8, 0, 3), gap(10, 0, 2)].into()));
        assert!(map.set_gaps([].into()));
        assert_eq!(map.row_count(), 10);
        assert_eq!(map.line_to_row(6), 6);
        assert_eq!(map.row_to_line(6), 6);
    }
}
