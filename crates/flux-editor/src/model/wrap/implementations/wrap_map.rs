use std::rc::Rc;
use std::sync::Arc;

use flux_core::movement::Direction;
use flux_core::text::{line_ending_len, line_len, line_start};
use flux_core::transaction::Operation;
use flux_core::{Range, Rope, RopeSlice, TextChange};
use gpui::{Font, Pixels, WindowTextSystem};

use crate::model::wrap::{
    Gap, Gaps, LINES_PER_FRAME, LineWraps, Measure, RowSpan, Widths, WrapMap, WrapParams,
    char_advance, line_chars, measure_line, wrap_items,
};

impl WrapMap {
    /// The map of a new or reloaded document.
    pub fn reset(&mut self, text: &Rope) {
        self.line_count = text.len_lines();
        self.params = None;
        self.pending = None;
        self.lines.clear();
        self.starts.clear();
        self.place_gaps();
    }

    /// What the view's host draws apart ([`Gap`]). `true` — the rows changed.
    pub fn set_gaps(&mut self, gaps: Rc<[Gap]>) -> bool {
        if Rc::ptr_eq(&gaps, &self.gaps.list) || *gaps == *self.gaps.list {
            return false;
        }
        self.gaps.list = gaps;
        self.place_gaps();
        true
    }

    /// The gaps, for drawing their empty rows.
    pub fn gaps(&self) -> &Gaps {
        &self.gaps
    }

    pub fn has_gaps(&self) -> bool {
        !self.gaps.list.is_empty()
    }

    fn place_gaps(&mut self) {
        if self.gaps.list.is_empty() {
            self.gaps.placed.clear();
            return;
        }
        let mut gaps = std::mem::take(&mut self.gaps);
        gaps.place(|line| self.row_in_text(line));
        self.gaps = gaps;
    }

    /// Soft wraps on or off; turned on, the lines are wrapped at the next layout.
    pub fn set_enabled(&mut self, on: bool) {
        if self.enabled == on {
            return;
        }
        self.enabled = on;
        self.params = None;
        self.pending = None;
        self.lines = Vec::new();
        self.starts = Vec::new();
        self.place_gaps();
    }

    /// Lays the rows out for `params` (the editor's width) with the code font: wraps the lines
    /// again when the width or the indent changed — `focus` (the lines on screen) at once, the rest
    /// `LINES_PER_FRAME` at a time ([`WrapMap::pending`] until done). `true` — the rows changed.
    pub fn layout(
        &mut self,
        text: &Rope,
        params: WrapParams,
        focus: std::ops::Range<usize>,
        text_system: &Arc<WindowTextSystem>,
        font: &Font,
        font_size: Pixels,
    ) -> bool {
        if !self
            .widths
            .as_ref()
            .is_some_and(|widths| widths.is_for(font, font_size))
        {
            let measure = Measure::new(text_system.clone(), font.clone(), font_size);
            self.widths = Some(Widths::Font(Box::new(measure)));
            self.params = None;
        }
        self.layout_rows(text, params, focus)
    }

    /// [`WrapMap::layout`] with the widths at hand.
    pub(in crate::model::wrap) fn layout_rows(
        &mut self,
        text: &Rope,
        params: WrapParams,
        focus: std::ops::Range<usize>,
    ) -> bool {
        if self.line_count != text.len_lines() {
            self.line_count = text.len_lines();
            self.place_gaps();
        }
        if !self.enabled {
            return false;
        }
        if self.params != Some(params) || self.lines.len() != self.line_count {
            self.params = Some(params);
            // Until wrapped, a line keeps its rows at the old width (one row the first time).
            self.lines.resize_with(self.line_count, LineWraps::default);
            self.pending = Some(0);
        }
        let Some(next) = self.pending else {
            return false;
        };
        for line in focus.start.max(next)..focus.end.min(self.line_count) {
            self.lines[line] = self.wrap_line(text.line(line), &params);
        }
        let end = (next + LINES_PER_FRAME).min(self.line_count);
        for (line, slice) in (next..end).zip(text.lines_at(next)) {
            self.lines[line] = self.wrap_line(slice, &params);
        }
        self.pending = (end < self.line_count).then_some(end);
        self.count_rows();
        true
    }

    /// Lines are still to be wrapped at the current width: the editor asks for another frame.
    pub fn pending(&self) -> bool {
        self.enabled && self.pending.is_some()
    }

    /// `text` wrapped `width` characters wide, each of them as wide as another (the tests' map).
    #[cfg(test)]
    pub(crate) fn wrapped_at(text: &Rope, width: f32) -> Self {
        let params = WrapParams {
            width,
            space: 1.,
            keep_indent: false,
            extra_indent: 0,
        };
        let mut map = Self {
            enabled: true,
            widths: Some(Widths::Fixed),
            ..Self::default()
        };
        map.reset(text);
        map.layout_rows(text, params, 0..text.len_lines());
        map
    }

    /// Wraps every line at once (the tests' layout).
    #[cfg(test)]
    pub(in crate::model::wrap) fn wrap_all(&mut self, text: &Rope) {
        let Some(params) = self.params else {
            return;
        };
        let mut lines = Vec::with_capacity(self.line_count);
        for line in text.lines() {
            lines.push(self.wrap_line(line, &params));
        }
        lines.truncate(self.line_count);
        lines.resize_with(self.line_count, LineWraps::default);
        self.lines = lines;
        self.pending = None;
        self.count_rows();
    }

    fn wrap_line(&mut self, line: RopeSlice, params: &WrapParams) -> LineWraps {
        let Some(widths) = self.widths.as_mut() else {
            return LineWraps::default();
        };
        let len = line.len_chars() - line_ending_len(line);
        // A line of ASCII without tabs that fits: one row, without measuring its characters.
        if widths.monospace()
            && len as f32 * params.space <= params.width
            && line.len_bytes() == line.len_chars()
            && !line
                .chars()
                .take(len)
                .any(|c| c == '\t' || c.is_ascii_control())
        {
            return LineWraps::default();
        }
        let mut items = std::mem::take(&mut self.scratch);
        measure_line(
            line_chars(line),
            &mut |c| widths.width(c),
            params.space,
            &mut items,
        );
        let wraps = wrap_items(&items, params);
        self.scratch = items;
        wraps
    }

    fn count_rows(&mut self) {
        self.starts.clear();
        self.starts.reserve(self.lines.len() + 1);
        let mut row = 0;
        for wraps in &self.lines {
            self.starts.push(row);
            row += wraps.breaks.len() + 1;
        }
        self.starts.push(row);
        self.place_gaps();
    }

    /// The document changed: the lines the edit touched are wrapped again.
    pub fn edited(&mut self, text: &Rope, changes: &[TextChange]) {
        let laid_out = self.laid_out();
        self.line_count = text.len_lines();
        if !laid_out {
            self.place_gaps();
            return;
        }
        let Some(params) = self.params else {
            return;
        };
        for (index, change) in changes.iter().enumerate() {
            let new = changes.get(index + 1).map_or(text, |next| &next.old_text);
            // The edited regions, as (old start, old end, new start, new end), from the last: the
            // lines before a region keep their indices while it is replaced.
            let mut regions: Vec<(usize, usize, usize, usize)> = Vec::new();
            let (mut old_pos, mut new_pos) = (0, 0);
            for op in change.changes.ops() {
                let (old_len, new_len) = match op {
                    Operation::Retain(n) => {
                        old_pos += n;
                        new_pos += n;
                        continue;
                    }
                    Operation::Delete(n) => (*n, 0),
                    Operation::Insert(text) => (0, text.chars().count()),
                };
                match regions.last_mut() {
                    Some(last) if last.1 == old_pos && last.3 == new_pos => {
                        last.1 += old_len;
                        last.3 += new_len;
                    }
                    _ => regions.push((old_pos, old_pos + old_len, new_pos, new_pos + new_len)),
                }
                old_pos += old_len;
                new_pos += new_len;
            }
            let old = &change.old_text;
            // Lines still waiting for the width: from the first one edited on, as they may have
            // moved.
            if let (Some(pending), Some(&(old_start, ..))) = (self.pending, regions.first()) {
                self.pending = Some(pending.min(old.char_to_line(old_start)));
            }
            for &(old_start, old_end, new_start, new_end) in regions.iter().rev() {
                let old_lines =
                    old.char_to_line(old_start)..old.char_to_line(old_end.min(old.len_chars())) + 1;
                let first = new.char_to_line(new_start);
                let last = new.char_to_line(new_end.min(new.len_chars()));
                let wrapped: Vec<LineWraps> = (first..=last)
                    .map(|line| self.wrap_line(new.line(line), &params))
                    .collect();
                let end = old_lines.end.min(self.lines.len());
                let start = old_lines.start.min(end);
                self.lines.splice(start..end, wrapped);
            }
        }
        // A lost track (it shouldn't happen) wraps everything again at the next layout.
        if self.lines.len() != self.line_count {
            self.params = None;
            self.pending = None;
            self.lines.clear();
            self.starts.clear();
            self.place_gaps();
            return;
        }
        self.count_rows();
    }

    /// Long lines wrap at the editor's width.
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// The rows are laid out: soft wraps are on and the lines were wrapped at a width.
    pub fn laid_out(&self) -> bool {
        self.enabled && self.params.is_some() && self.starts.len() == self.line_count + 1
    }

    /// The rows of the text alone, at least 1.
    fn text_rows(&self) -> usize {
        if self.laid_out() {
            self.starts[self.line_count].max(1)
        } else {
            self.line_count.max(1)
        }
    }

    /// The first row of `line` in the text alone.
    fn text_row(&self, line: usize) -> usize {
        if self.laid_out() {
            self.starts[line.min(self.line_count.saturating_sub(1))]
        } else {
            line.min(self.text_rows() - 1)
        }
    }

    /// The first row of `line` in the text alone, without what the host hides and adds; for the line
    /// past the last one, the number of rows.
    pub fn row_in_text(&self, line: usize) -> usize {
        match line < self.line_count {
            true => self.text_row(line),
            false => self.text_rows(),
        }
    }

    /// The document's lines.
    pub fn line_count(&self) -> usize {
        self.line_count
    }

    /// The line on `row` of the text alone.
    fn text_line(&self, row: usize) -> usize {
        let last = self.line_count.saturating_sub(1);
        if self.laid_out() {
            self.starts
                .partition_point(|&start| start <= row)
                .saturating_sub(1)
                .min(last)
        } else {
            row.min(last)
        }
    }

    /// Display rows in the document, at least 1.
    pub fn row_count(&self) -> usize {
        self.text_rows()
            .saturating_add_signed(self.gaps.total_shift())
            .max(1)
    }

    /// The first display row of `line`; of a hidden one, where its gap is.
    pub fn line_to_row(&self, line: usize) -> usize {
        let line = line.min(self.line_count.saturating_sub(1));
        match self.gaps.at_line(line) {
            None => self.text_row(line),
            Some((gap, placed)) if line < gap.line + gap.hides => placed.row,
            Some((_, placed)) => self.text_row(line).saturating_add_signed(placed.shift),
        }
    }

    /// The line shown on display `row`; rows past the end give the last line, an empty row the line
    /// after it.
    pub fn row_to_line(&self, row: usize) -> usize {
        match self.gaps.at_row(row) {
            None => self.text_line(row),
            Some((gap, placed)) if row < placed.row + gap.rows => {
                self.shown_line(gap.line + gap.hides)
            }
            Some((_, placed)) => self.text_line(row.saturating_add_signed(-placed.shift)),
        }
    }

    /// The line that keeps `row` in its place when the rows change: of a fold, the first line it
    /// hides — opened, it starts there.
    pub fn line_at_top(&self, row: usize) -> usize {
        match self.gaps.over(row) {
            Some((gap, _)) if gap.hides > 0 => gap.line,
            _ => self.row_to_line(row),
        }
    }

    /// Whether the view's host hides `line`.
    pub fn hides(&self, line: usize) -> bool {
        self.gaps
            .at_line(line)
            .is_some_and(|(gap, _)| line < gap.line + gap.hides)
    }

    /// `line`, or the first one after it that is shown; past the end, the last one shown.
    fn shown_line(&self, line: usize) -> usize {
        let mut line = line;
        while let Some((gap, _)) = self.gaps.at_line(line)
            && line < gap.line + gap.hides
        {
            line = gap.line + gap.hides;
        }
        if line < self.line_count {
            return line;
        }
        let mut line = self.line_count.saturating_sub(1);
        while let Some((gap, _)) = self.gaps.at_line(line)
            && line < gap.line + gap.hides
            && gap.line > 0
        {
            line = gap.line - 1;
        }
        line
    }

    /// The runs of lines shown among `lines`.
    pub fn shown_runs(&self, lines: std::ops::Range<usize>) -> Vec<std::ops::Range<usize>> {
        let mut runs = Vec::new();
        let mut start = lines.start;
        for gap in self.gaps.list.iter().filter(|gap| gap.hides > 0) {
            let hidden = gap.line..gap.line + gap.hides;
            if hidden.end <= start {
                continue;
            }
            if hidden.start >= lines.end {
                break;
            }
            if hidden.start > start {
                runs.push(start..hidden.start);
            }
            start = hidden.end;
        }
        if start < lines.end {
            runs.push(start..lines.end);
        }
        runs
    }

    /// The row of the text `row` is, or the nearest one going `dir` when it is an empty one.
    fn row_with_text(&self, row: usize, dir: Direction) -> usize {
        let mut row = row;
        while let Some((gap, placed)) = self.gaps.over(row) {
            match dir {
                Direction::Backward if placed.row > 0 => row = placed.row - 1,
                // Nothing above: the first line shown below.
                _ => return self.line_to_row(self.shown_line(gap.line + gap.hides)),
            }
        }
        row
    }

    /// How many lines the caret on `line` moves by to go `count` rows up or down where every line
    /// is one row, over the empty rows and the hidden lines. From the last row shown it goes on to
    /// the next line, hidden or not: the host shows the caret's line.
    pub fn lines_by_rows(&self, line: usize, dir: Direction, count: usize) -> usize {
        let row = self.line_to_row(line);
        let target = match dir {
            Direction::Backward => row.saturating_sub(count),
            Direction::Forward => (row + count).min(self.row_count() - 1),
        };
        let shown = self.row_to_line(self.row_with_text(target, dir));
        let moved = match dir {
            Direction::Backward => line.saturating_sub(shown),
            Direction::Forward => shown.saturating_sub(line),
        };
        moved.max(1)
    }

    /// How many display rows `line` takes; a hidden one, none.
    pub fn line_rows(&self, line: usize) -> usize {
        if self.hides(line) {
            return 0;
        }
        self.wraps(line).map_or(1, |wraps| wraps.breaks.len() + 1)
    }

    /// Where `line`'s rows start; `None` — one row (or soft wraps off).
    pub fn wraps(&self, line: usize) -> Option<&LineWraps> {
        self.laid_out()
            .then(|| self.lines.get(line))
            .flatten()
            .filter(|wraps| !wraps.breaks.is_empty())
    }

    /// The row of `line` (0 — its first) the caret at `column` is on. At a soft wrap the caret is
    /// at the start of the next row, as editors show it.
    pub fn row_in_line(&self, line: usize, column: usize) -> usize {
        self.wraps(line).map_or(0, |wraps| {
            wraps.breaks.partition_point(|&at| at as usize <= column)
        })
    }

    /// The display row of the caret at `pos`.
    pub fn row_of(&self, text: &Rope, pos: usize) -> usize {
        let pos = pos.min(text.len_chars());
        let line = text.char_to_line(pos);
        let row = self.line_to_row(line);
        match self.hides(line) {
            true => row,
            false => row + self.row_in_line(line, pos - line_start(text, line)),
        }
    }

    /// Row `row` of `line` (0 — its first).
    pub fn row_span(&self, text: &Rope, line: usize, row: usize) -> RowSpan {
        let len = line_len(text, line);
        let Some(wraps) = self.wraps(line) else {
            return RowSpan {
                start: 0,
                end: len,
                x: 0.,
                display: 0,
                wraps: false,
            };
        };
        let row = row.min(wraps.breaks.len());
        let start = match row {
            0 => 0,
            _ => wraps.breaks[row - 1] as usize,
        };
        RowSpan {
            start,
            end: wraps.breaks.get(row).map_or(len, |&at| at as usize),
            x: if row == 0 { 0. } else { wraps.indent },
            display: match row {
                0 => 0,
                _ => wraps.display_columns[row - 1],
            },
            wraps: row < wraps.breaks.len(),
        }
    }

    /// The x of the caret at `column` of `line` on its row, from the text's left edge, as the
    /// characters' widths add up.
    pub fn x_of_column(&mut self, text: &Rope, line: usize, column: usize) -> f32 {
        let span = self.row_span(text, line, self.row_in_line(line, column));
        let Some(space) = self.params.map(|params| params.space) else {
            return 0.;
        };
        let Some(widths) = self.widths.as_mut() else {
            return 0.;
        };
        let mut x = span.x;
        let mut display = span.display;
        let column = column.clamp(span.start, span.end);
        for c in text.line(line).slice(span.start..column).chars() {
            let (width, columns) = char_advance(c, display, space, widths);
            x += width;
            display += columns;
        }
        x
    }

    /// The column of row `row` of `line` closest to `x` (from the text's left edge). A wrapped
    /// row's end is the next row's start: the caret stays before its last character.
    pub fn column_for_x(&mut self, text: &Rope, line: usize, row: usize, x: f32) -> usize {
        let span = self.row_span(text, line, row);
        let last = if span.wraps && span.end > span.start {
            span.end - 1
        } else {
            span.end
        };
        let Some(space) = self.params.map(|params| params.space) else {
            return span.start;
        };
        let Some(widths) = self.widths.as_mut() else {
            return span.start;
        };
        let mut left = span.x;
        let mut display = span.display;
        let mut column = span.start;
        for c in text.line(line).slice(span.start..last).chars() {
            let (width, columns) = char_advance(c, display, space, widths);
            // Past the middle of the character: after it.
            if x < left + width / 2. {
                return column;
            }
            left += width;
            display += columns;
            column += 1;
        }
        column
    }

    /// ↑ / ↓ by display rows (`count` of them), keeping the caret's x: a goal kept in pixels while
    /// it passes short rows.
    pub fn move_vertically(
        &mut self,
        text: &Rope,
        range: Range,
        dir: Direction,
        count: usize,
        extend: bool,
    ) -> Range {
        let head = range.head.min(text.len_chars());
        let line = text.char_to_line(head);
        let column = head - line_start(text, line);
        let row = self.row_of(text, head);
        let goal = match range.goal_column {
            Some(goal) => goal as f32,
            None => self.x_of_column(text, line, column),
        };
        let first_row = self.row_with_text(0, Direction::Forward);
        let last_row = self.row_with_text(self.row_count() - 1, Direction::Backward);
        let target = match dir {
            Direction::Backward if row <= first_row => {
                return self.past_what_is_shown(text, range, line, dir, goal, extend);
            }
            Direction::Forward if row >= last_row => {
                return self.past_what_is_shown(text, range, line, dir, goal, extend);
            }
            Direction::Backward => row.saturating_sub(count),
            Direction::Forward => (row + count).min(last_row),
        };
        let target = self.row_with_text(target, dir);
        let target_line = self.row_to_line(target);
        let in_line = target - self.line_to_row(target_line);
        let column = self.column_for_x(text, target_line, in_line, goal);
        range
            .put_cursor(line_start(text, target_line) + column, extend)
            .with_goal_column(Some(goal.round().max(0.) as usize))
    }

    /// From the first or the last row shown the caret goes on to the next line, which the host hides
    /// (it shows the caret's line then); with no line there, to the end of the text.
    fn past_what_is_shown(
        &mut self,
        text: &Rope,
        range: Range,
        line: usize,
        dir: Direction,
        goal: f32,
        extend: bool,
    ) -> Range {
        let (next, row) = match dir {
            Direction::Backward if line == 0 => return range.put_cursor(0, extend),
            Direction::Backward => (line - 1, usize::MAX),
            Direction::Forward if line + 1 >= self.line_count => {
                return range.put_cursor(text.len_chars(), extend);
            }
            Direction::Forward => (line + 1, 0),
        };
        let column = self.column_for_x(text, next, row, goal);
        range
            .put_cursor(line_start(text, next) + column, extend)
            .with_goal_column(Some(goal.round().max(0.) as usize))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soft_wraps_off_is_a_row_per_line() {
        let text = Rope::from_str("a\nb\nc");
        let mut map = WrapMap::default();
        map.reset(&text);
        assert!(!map.laid_out());
        assert_eq!(map.row_count(), 3);
        assert_eq!(map.line_to_row(2), 2);
        assert_eq!(map.row_to_line(7), 2);
        assert_eq!(map.row_in_line(1, 5), 0);
        assert_eq!(map.line_rows(0), 1);
    }
}
