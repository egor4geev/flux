use std::ops::Range;

use flux_core::Rope;
use lsp_types::Position;

use crate::model::position::Lines;

pub fn to_lsp(text: &Rope, pos: usize) -> Position {
    Lines::new(text).to_lsp(pos)
}

/// Clamped: a line past the end is the end of the document, a column past the end of the line
/// is the end of the line (before the line break).
pub fn from_lsp(text: &Rope, position: Position) -> usize {
    Lines::new(text).from_lsp(position)
}

pub fn range_to_lsp(text: &Rope, range: Range<usize>) -> lsp_types::Range {
    Lines::new(text).range_to_lsp(range)
}

pub fn range_from_lsp(text: &Rope, range: lsp_types::Range) -> Range<usize> {
    Lines::new(text).range_from_lsp(range)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::position::Rng;

    /// Reference conversion straight from the LSP rules, on a string.
    fn reference_to_lsp(text: &str, pos: usize) -> Position {
        let chars: Vec<char> = text.chars().collect();
        let (mut line, mut column) = (0, 0);
        let mut i = 0;
        while i < pos {
            match chars[i] {
                '\r' if chars.get(i + 1) == Some(&'\n') && i + 1 < pos => {
                    line += 1;
                    column = 0;
                    i += 1;
                }
                '\n' | '\r' => {
                    line += 1;
                    column = 0;
                }
                c => column += c.len_utf16() as u32,
            }
            i += 1;
        }
        Position::new(line, column)
    }

    /// Reference: LSP lines of `text` as `(start, end before the break)` character indices.
    fn reference_lines(text: &str) -> Vec<(usize, usize)> {
        let chars: Vec<char> = text.chars().collect();
        let mut lines = Vec::new();
        let mut start = 0;
        let mut i = 0;
        while i < chars.len() {
            match chars[i] {
                '\r' if chars.get(i + 1) == Some(&'\n') => {
                    lines.push((start, i));
                    i += 2;
                    start = i;
                }
                '\n' | '\r' => {
                    lines.push((start, i));
                    i += 1;
                    start = i;
                }
                _ => i += 1,
            }
        }
        lines.push((start, chars.len()));
        lines
    }

    fn reference_from_lsp(text: &str, position: Position) -> usize {
        let chars: Vec<char> = text.chars().collect();
        let lines = reference_lines(text);
        let Some(&(start, end)) = lines.get(position.line as usize) else {
            return chars.len();
        };
        let mut units = 0;
        let mut pos = start;
        while pos < end {
            let width = chars[pos].len_utf16();
            // In the middle of a surrogate pair: the character itself (rounded down).
            if units + width > position.character as usize {
                break;
            }
            units += width;
            pos += 1;
        }
        pos
    }

    /// A position between the `\r` and `\n` of a CRLF: not expressible in LSP terms.
    fn inside_crlf(chars: &[char], pos: usize) -> bool {
        pos > 0 && chars[pos - 1] == '\r' && chars.get(pos) == Some(&'\n')
    }

    #[test]
    fn plain_lines_and_utf16_columns() {
        let text = Rope::from("fn main() {\n    let 😀 = \"Я\";\n}\n");
        assert_eq!(to_lsp(&text, 0), Position::new(0, 0));
        // "    let " is 8 units; the emoji is 2.
        assert_eq!(to_lsp(&text, 12 + 8), Position::new(1, 8));
        assert_eq!(to_lsp(&text, 12 + 9), Position::new(1, 10));
        assert_eq!(from_lsp(&text, Position::new(1, 10)), 12 + 9);
        // The middle of the surrogate pair rounds down to the emoji.
        assert_eq!(from_lsp(&text, Position::new(1, 9)), 12 + 8);
        assert_eq!(to_lsp(&text, text.len_chars()), Position::new(3, 0));
    }

    #[test]
    fn positions_past_the_end_are_clamped() {
        let text = Rope::from("ab\r\ncd\nef");
        // Past the end of the line: before its line break (CRLF included).
        assert_eq!(from_lsp(&text, Position::new(0, 99)), 2);
        assert_eq!(from_lsp(&text, Position::new(1, 99)), 6);
        assert_eq!(from_lsp(&text, Position::new(2, 99)), 9);
        // Past the last line: the end of the document.
        assert_eq!(from_lsp(&text, Position::new(3, 0)), 9);
        assert_eq!(from_lsp(&text, Position::new(99, 5)), 9);
        assert_eq!(to_lsp(&text, 99), Position::new(2, 2));
    }

    #[test]
    fn lone_cr_ends_a_line_for_both_rope_and_lsp() {
        let text = Rope::from("a\rb\r\nc");
        assert_eq!(to_lsp(&text, 2), Position::new(1, 0));
        assert_eq!(to_lsp(&text, 5), Position::new(2, 0));
        assert_eq!(from_lsp(&text, Position::new(2, 0)), 5);
    }

    #[test]
    fn rope_only_breaks_are_ordinary_characters_for_lsp() {
        // The rope sees five lines here, LSP two: FF and LS are inside line 0, and NEL in line 1.
        let text = Rope::from("a\u{c}b\u{2028}c\nd\u{85}e");
        assert_eq!(text.len_lines(), 5);
        assert_eq!(to_lsp(&text, 2), Position::new(0, 2));
        assert_eq!(to_lsp(&text, 4), Position::new(0, 4));
        assert_eq!(to_lsp(&text, 6), Position::new(1, 0));
        assert_eq!(to_lsp(&text, 9), Position::new(1, 3));
        assert_eq!(from_lsp(&text, Position::new(0, 4)), 4);
        assert_eq!(from_lsp(&text, Position::new(0, 99)), 5);
        assert_eq!(from_lsp(&text, Position::new(1, 2)), 8);
        assert_eq!(from_lsp(&text, Position::new(1, 99)), 9);
        assert_eq!(from_lsp(&text, Position::new(2, 0)), 9);
    }

    #[test]
    fn conversions_match_the_lsp_rules_on_random_texts() {
        let mut rng = Rng::new(7);
        for _ in 0..400 {
            let source = rng.text(60);
            let text = Rope::from(source.as_str());
            let lines = Lines::new(&text);
            let chars: Vec<char> = source.chars().collect();
            for pos in 0..=chars.len() {
                if inside_crlf(&chars, pos) {
                    continue;
                }
                let expected = reference_to_lsp(&source, pos);
                assert_eq!(lines.to_lsp(pos), expected, "{source:?} at {pos}");
                assert_eq!(lines.from_lsp(expected), pos, "{source:?} at {expected:?}");
            }
            for line in 0..reference_lines(&source).len() as u32 + 2 {
                for character in 0..12 {
                    let position = Position::new(line, character);
                    assert_eq!(
                        lines.from_lsp(position),
                        reference_from_lsp(&source, position),
                        "{source:?} at {position:?}"
                    );
                }
            }
        }
    }
}
