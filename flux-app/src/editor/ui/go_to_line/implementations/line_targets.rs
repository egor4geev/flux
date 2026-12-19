//! Reading a line and an optional column.

use crate::editor::ui::go_to_line::Target;

/// "12", "12:5", "12,5", " 12 : 5 ", "12:" are accepted; "0", "abc", "12:0", "1:2:3" are rejected.
pub(in crate::editor::ui::go_to_line) fn parse_target(text: &str) -> Option<Target> {
    let mut parts = text.trim().splitn(2, [':', ',']);
    let line = parse_positive(parts.next()?)?;
    let column = match parts.next().map(str::trim) {
        None | Some("") => None,
        Some(column) => Some(parse_positive(column)?),
    };
    Some(Target { line, column })
}

fn parse_positive(text: &str) -> Option<usize> {
    text.trim().parse().ok().filter(|&n| n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(line: usize, column: Option<usize>) -> Option<Target> {
        Some(Target { line, column })
    }

    #[test]
    fn line_and_optional_column() {
        assert_eq!(parse_target("12"), target(12, None));
        assert_eq!(parse_target("12:5"), target(12, Some(5)));
        assert_eq!(parse_target("12,5"), target(12, Some(5)));
        assert_eq!(parse_target("  12 : 5 "), target(12, Some(5)));
        assert_eq!(parse_target("12:"), target(12, None));
    }

    #[test]
    fn garbage_and_zero_are_rejected() {
        for text in [
            "", "  ", "abc", "0", "-3", "12:0", "12:x", "1:2:3", ":5", "1.5",
        ] {
            assert_eq!(parse_target(text), None, "{text:?}");
        }
    }
}
