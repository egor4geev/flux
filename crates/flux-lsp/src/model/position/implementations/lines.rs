use std::ops::Range;

use flux_core::Rope;
use flux_core::text::line_end;
use lsp_types::Position;

use crate::model::position::{Lines, extra_breaks};

impl<'a> Lines<'a> {
    pub fn new(text: &'a Rope) -> Self {
        Self {
            text,
            extra: extra_breaks(text),
        }
    }

    pub fn to_lsp(&self, pos: usize) -> Position {
        let text = self.text;
        let pos = pos.min(text.len_chars());
        let line = text.char_to_line(pos);
        // Every rope-only break before `pos` ends a rope line above `line`.
        let extra_before = self.extra.partition_point(|&p| p < pos);
        let start = self.lsp_line_start(line);
        let column = text.char_to_utf16_cu(pos) - text.char_to_utf16_cu(start);
        Position::new((line - extra_before) as u32, column as u32)
    }

    pub fn from_lsp(&self, position: Position) -> usize {
        let text = self.text;
        let target = position.line as usize;
        // The first rope line of LSP line `target` is the least `r` with `r - X(r) == target`,
        // where `X(r)` counts the rope-only breaks before rope line `r`. `r - X(r)` never
        // decreases, so iterating `r = target + X(r)` from `r = target` reaches it.
        let mut first = target;
        loop {
            if first >= text.len_lines() {
                return text.len_chars();
            }
            let start = text.line_to_char(first);
            let next = target + self.extra.partition_point(|&p| p < start);
            if next == first {
                break;
            }
            first = next;
        }
        // The LSP line goes on through rope lines that end with a rope-only break.
        let mut last = first;
        while last + 1 < text.len_lines() && self.is_extra(text.line_to_char(last + 1) - 1) {
            last += 1;
        }
        let start = text.char_to_utf16_cu(text.line_to_char(first));
        let end = text.char_to_utf16_cu(line_end(text, last));
        // In the middle of a surrogate pair the rope rounds down to the character.
        text.utf16_cu_to_char((start + position.character as usize).min(end))
    }

    pub fn range_to_lsp(&self, range: Range<usize>) -> lsp_types::Range {
        lsp_types::Range::new(self.to_lsp(range.start), self.to_lsp(range.end))
    }

    pub fn range_from_lsp(&self, range: lsp_types::Range) -> Range<usize> {
        let start = self.from_lsp(range.start);
        start..self.from_lsp(range.end).max(start)
    }

    /// The first character of the LSP line that contains rope line `line`.
    fn lsp_line_start(&self, mut line: usize) -> usize {
        let mut start = self.text.line_to_char(line);
        while line > 0 && self.is_extra(start - 1) {
            line -= 1;
            start = self.text.line_to_char(line);
        }
        start
    }

    fn is_extra(&self, pos: usize) -> bool {
        !self.extra.is_empty() && self.extra.binary_search(&pos).is_ok()
    }
}
