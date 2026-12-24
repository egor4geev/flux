//! The caret by the rows on screen: ↑ and ↓, pages, Home and End, a caret above or below.

use flux_core::movement::{self, Direction};
use flux_core::text::line_start;
use flux_core::{Range, Rope, Selection};
use gpui::Context;

use crate::Editor;

impl Editor {
    fn page_lines(&self) -> usize {
        self.layout
            .as_ref()
            .map_or(20, |layout| layout.visible_lines().saturating_sub(1).max(1))
    }

    /// Page Up / Page Down: the view turns a page and the caret goes with it. The view glides, from
    /// wherever it is (a held key keeps it gliding); the caret is there at once.
    pub(in crate::ui::view) fn page(&mut self, dir: Direction, cx: &mut Context<Self>) {
        let lines = self.page_lines();
        let target = self.layout.as_ref().map(|layout| {
            let lh = f32::from(layout.line_height);
            let delta = lines as f32 * lh;
            let max = self.wrap.row_count().saturating_sub(1) as f32 * lh;
            let target = self.scroll_destination()
                + match dir {
                    Direction::Backward => -delta,
                    Direction::Forward => delta,
                };
            target.clamp(0., max)
        });
        self.vertical(dir, lines, false, cx);
        if let Some(y) = target {
            self.glide_to(y);
        }
        // At the end of the document the caret's autoscroll moves the view on: that glides too.
        self.glide_next = true;
    }

    /// ↑ / ↓ (`count` rows, Page Up / Page Down): by display rows when the lines wrap, keeping the
    /// caret's x; otherwise by lines, keeping its column.
    pub(in crate::ui::view) fn vertical(
        &mut self,
        dir: Direction,
        count: usize,
        extend: bool,
        cx: &mut Context<Self>,
    ) {
        let text = self.document.text().clone();
        let selection = self.document.selection().clone();
        let selection =
            selection.transform(|range| self.rows_away(&text, *range, dir, count, extend));
        self.set_selection(selection, cx);
    }

    /// `range` with its head `count` rows up or down.
    fn rows_away(
        &mut self,
        text: &Rope,
        range: Range,
        dir: Direction,
        count: usize,
        extend: bool,
    ) -> Range {
        if self.wrap.laid_out() {
            return self.wrap.move_vertically(text, range, dir, count, extend);
        }
        // Over the lines a host hides and the empty rows it adds.
        let count = match self.wrap.has_gaps() {
            true => {
                let line = text.char_to_line(range.head.min(text.len_chars()));
                self.wrap.lines_by_rows(line, dir, count)
            }
            false => count,
        };
        movement::move_vertically(text, range, dir, count, extend)
    }

    /// Home: on a wrapped part of a line, first to the start of its row, then as on the line
    /// (the first non-blank character, column 0), as JetBrains IDEs do with soft wraps.
    pub(in crate::ui::view) fn home(&mut self, extend: bool, cx: &mut Context<Self>) {
        let text = self.document.text().clone();
        let wrap = &self.wrap;
        let selection = self.document.selection().transform(|range| {
            let head = range.head.min(text.len_chars());
            let line = text.char_to_line(head);
            let start = line_start(&text, line);
            let row = wrap.row_in_line(line, head - start);
            let span = wrap.row_span(&text, line, row);
            if row > 0 && head != start + span.start {
                range.put_cursor(start + span.start, extend)
            } else {
                movement::move_line_start(&text, *range, extend)
            }
        });
        self.set_selection(selection, cx);
    }

    /// End: on a row the line wraps after, first to the end of the row (before the wrap), then to
    /// the end of the line.
    pub(in crate::ui::view) fn end(&mut self, extend: bool, cx: &mut Context<Self>) {
        let text = self.document.text().clone();
        let wrap = &self.wrap;
        let selection = self.document.selection().transform(|range| {
            let head = range.head.min(text.len_chars());
            let line = text.char_to_line(head);
            let start = line_start(&text, line);
            let span = wrap.row_span(&text, line, wrap.row_in_line(line, head - start));
            let row_end = start + span.end.saturating_sub(1).max(span.start);
            if span.wraps && head != row_end {
                range.put_cursor(row_end, extend)
            } else {
                movement::move_line_end(&text, *range, extend)
            }
        });
        self.set_selection(selection, cx);
    }

    pub(in crate::ui::view) fn add_cursor(&mut self, dir: Direction, cx: &mut Context<Self>) {
        let text = self.document.text().clone();
        let selection = self.document.selection();
        let edge = match dir {
            Direction::Backward => selection.ranges()[0],
            Direction::Forward => *selection.ranges().last().unwrap(),
        };
        let new = self.rows_away(&text, Range::point(edge.head), dir, 1, false);
        let selection = self.document.selection();
        if new.head == edge.head {
            return;
        }
        let mut ranges = selection.ranges().to_vec();
        ranges.push(new);
        let primary = ranges.len() - 1;
        self.set_selection(Selection::new(ranges, primary), cx);
    }
}
