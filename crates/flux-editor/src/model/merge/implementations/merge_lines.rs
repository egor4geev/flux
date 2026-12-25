//! Lines of the merge: ranges, the blocks they touch.

use std::ops::Range;

use flux_core::transaction::Operation as Op;
use flux_core::{ChangeSet, Rope};

/// `second` after `first`, on a line of its own.
pub fn join(first: &str, second: &str) -> String {
    if !first.is_empty() && !first.ends_with('\n') && !second.is_empty() {
        format!("{first}\n{second}")
    } else {
        format!("{first}{second}")
    }
}

/// How many lines a text has (the last one may lack its line break).
pub fn line_count(text: &str) -> u32 {
    let breaks = text.matches('\n').count();
    let partial = !text.is_empty() && !text.ends_with('\n');
    (breaks + usize::from(partial)) as u32
}

/// Byte ranges of the lines, each with its line break.
pub fn line_ranges(text: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut start = 0;
    for (at, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            ranges.push(start..at + 1);
            start = at + 1;
        }
    }
    if start < text.len() {
        ranges.push(start..text.len());
    }
    ranges
}

/// The first character of a line; past the last line — the end of the text.
pub fn char_of_line(text: &Rope, line: u32) -> usize {
    let line = line as usize;
    if line >= text.len_lines() {
        text.len_chars()
    } else {
        text.line_to_char(line)
    }
}

/// The line a block starting at character `pos` starts on.
pub fn start_line(text: &Rope, pos: usize) -> u32 {
    text.char_to_line(pos.min(text.len_chars())) as u32
}

/// The line after a block ending at character `pos`: the line itself when `pos` starts it,
/// otherwise the next one (the block takes the line it ends inside).
pub fn end_line(text: &Rope, pos: usize) -> u32 {
    let len = text.len_chars();
    if pos >= len {
        let lines = text.len_lines();
        let terminated = len == 0 || text.char(len - 1) == '\n';
        return (if terminated { lines - 1 } else { lines }) as u32;
    }
    let line = text.char_to_line(pos);
    if text.line_to_char(line) == pos {
        line as u32
    } else {
        line as u32 + 1
    }
}

/// The text of lines `range` of a rope.
pub fn block_text(text: &Rope, range: &Range<u32>) -> String {
    let start = char_of_line(text, range.start);
    let end = char_of_line(text, range.end).max(start);
    text.slice(start..end).to_string()
}

/// Whether a change touches the characters `start..end` (an empty range: the point).
pub fn touches(changes: &ChangeSet, start: usize, end: usize) -> bool {
    let mut old = 0;
    for op in changes.ops() {
        match op {
            Op::Retain(n) => old += n,
            Op::Delete(n) => {
                let (from, to) = (old, old + n);
                let hit = if start == end {
                    from <= start && start <= to
                } else {
                    from < end && to > start
                };
                if hit {
                    return true;
                }
                old += n;
            }
            Op::Insert(_) => {
                let hit = if start == end {
                    old == start
                } else {
                    start <= old && old < end
                };
                if hit {
                    return true;
                }
            }
        }
        if old > end {
            break;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_helpers() {
        assert_eq!(line_count(""), 0);
        assert_eq!(line_count("a\n"), 1);
        assert_eq!(line_count("a\nb"), 2);
        assert_eq!(join("a", "b"), "a\nb");
        assert_eq!(join("a\n", "b\n"), "a\nb\n");
        assert_eq!(join("", "b"), "b");
        let text = Rope::from_str("a\nbc");
        assert_eq!(end_line(&text, text.len_chars()), 2);
        assert_eq!(end_line(&text, 2), 1);
        assert_eq!(end_line(&text, 3), 2);
        let text = Rope::from_str("a\n");
        assert_eq!(end_line(&text, 2), 1);
        assert_eq!(end_line(&Rope::from_str(""), 0), 0);
        assert_eq!(start_line(&text, 2), 1);
        assert_eq!(char_of_line(&text, 5), 2);
    }
}
