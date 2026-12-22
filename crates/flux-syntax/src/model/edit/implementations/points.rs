use flux_core::Rope;
use tree_sitter::Point;

use crate::model::edit::Points;
use crate::model::text::count_byte;

impl<'a> Points<'a> {
    pub(in crate::model::edit) fn new(text: &'a Rope, newlines: usize) -> Self {
        if text.len_lines() == newlines + 1 {
            Self::Lines(text)
        } else {
            Self::Scan {
                text,
                byte: 0,
                row: 0,
                row_start: 0,
            }
        }
    }

    pub(in crate::model::edit) fn at(&mut self, byte: usize) -> Point {
        match self {
            // A position between `\r` and `\n` stays on the `\r` line in ropey, just as in
            // tree-sitter.
            Self::Lines(text) => {
                let row = text.byte_to_line(byte);
                Point::new(row, byte - text.line_to_byte(row))
            }
            Self::Scan {
                text,
                byte: scanned,
                row,
                row_start,
            } => {
                debug_assert!(byte >= *scanned, "points must be requested in order");
                while *scanned < byte {
                    let (chunk, chunk_start, _, _) = text.chunk_at_byte(*scanned);
                    let to = (byte - chunk_start).min(chunk.len());
                    let bytes = &chunk.as_bytes()[*scanned - chunk_start..to];
                    if let Some(last) = bytes.iter().rposition(|&b| b == b'\n') {
                        *row += count_byte(bytes, b'\n');
                        *row_start = *scanned + last + 1;
                    }
                    *scanned += bytes.len();
                }
                Point::new(*row, byte - *row_start)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::text::count_newlines;

    /// A point by tree-sitter's definition, computed by direct counting.
    fn naive_point(text: &str, byte: usize) -> Point {
        let before = &text.as_bytes()[..byte];
        let row = count_byte(before, b'\n');
        let row_start = before
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |i| i + 1);
        Point::new(row, byte - row_start)
    }

    fn check_points(text: &str) {
        let rope = Rope::from_str(text);
        let mut points = Points::new(&rope, count_newlines(&rope));
        for byte in (0..=text.len()).filter(|&b| text.is_char_boundary(b)) {
            assert_eq!(
                points.at(byte),
                naive_point(text, byte),
                "{text:?} at {byte}"
            );
        }
    }

    #[test]
    fn points_with_plain_line_breaks() {
        let text = "fn main() {\r\n    let ы = \"👍🏽\";\n}\n";
        let rope = Rope::from_str(text);
        assert!(matches!(Points::new(&rope, 3), Points::Lines(_)));
        check_points(text);
        check_points("");
        check_points("\n\n");
        check_points("\r\n");
    }

    #[test]
    fn points_with_foreign_line_breaks() {
        for text in [
            "a\rb\nc",
            "a\u{2028}b\nв\u{2029}г\n",
            "x\u{b}y\u{c}z\u{85}w\n\r",
            "\r\r\r\n",
            "only\rcarriage\rreturns",
        ] {
            let rope = Rope::from_str(text);
            assert!(matches!(
                Points::new(&rope, count_newlines(&rope)),
                Points::Scan { .. }
            ));
            check_points(text);
        }
    }
}
