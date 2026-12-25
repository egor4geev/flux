use flux_core::text::{indentation, line_end, line_start};
use flux_core::{Assoc, ChangeSet, Range, Rope, Selection, Transaction};

/// Smart newline insertion:
/// - when the caret sits between a matching `{…}`, `[…]`, or `(…)` pair (ignoring spaces/tabs
///   between the brackets, e.g. `{ | }`, `[ | ]`, `( | )`), removes those inner spaces and splits
///   the pair onto three lines with one extra indent level on the middle line;
/// - when the text before the caret on the line ends with `{`, `[`, or `(` (ignoring trailing
///   spaces/tabs), indents the new line by one `indent_unit`;
/// - otherwise keeps the current line's indentation (matching [`flux_core::edit::insert_newline`]).
pub fn insert_newline(
    text: &Rope,
    selection: &Selection,
    line_ending: &str,
    indent_unit: &str,
) -> Transaction {
    let mut changes: Vec<(usize, usize, Option<String>)> = Vec::with_capacity(selection.len());
    let mut targets: Vec<(usize, usize)> = Vec::with_capacity(selection.len());

    for range in selection.iter() {
        let line = text.char_to_line(range.from());
        let start = line_start(text, line);
        let indent: String = indentation(text, line)
            .chars()
            .take(range.from() - start)
            .collect();
        let before = text.slice(start..range.from()).to_string();
        let opener = before
            .trim_end_matches([' ', '\t'])
            .chars()
            .last()
            .filter(|c| matches!(c, '{' | '[' | '('));
        let expected_close = opener.map(matching_close);

        let end_line = text.char_to_line(range.to());
        let after = text.slice(range.to()..line_end(text, end_line)).to_string();
        let after_ws_chars = after.chars().take_while(|&c| c == ' ' || c == '\t').count();
        let closes_pair =
            expected_close.is_some() && after.chars().nth(after_ws_chars) == expected_close;

        let (del_start, del_end, insert, caret_offset) = if closes_pair {
            let before_ws_chars = before
                .chars()
                .rev()
                .take_while(|&c| c == ' ' || c == '\t')
                .count();
            let candidate_start = range.from() - before_ws_chars;
            let overlaps = changes
                .last()
                .is_some_and(|(_, prev_end, _)| *prev_end > candidate_start);
            let del_start = if overlaps {
                range.from()
            } else {
                candidate_start
            };
            let del_end = range.to() + after_ws_chars;
            let middle = format!("{line_ending}{indent}{indent_unit}");
            let insert = format!("{middle}{line_ending}{indent}");
            (del_start, del_end, insert, middle.chars().count())
        } else if opener.is_some() {
            let insert = format!("{line_ending}{indent}{indent_unit}");
            let offset = insert.chars().count();
            (range.from(), range.to(), insert, offset)
        } else {
            let insert = format!("{line_ending}{indent}");
            let offset = insert.chars().count();
            (range.from(), range.to(), insert, offset)
        };

        changes.push((del_start, del_end, Some(insert)));
        targets.push((del_start, caret_offset));
    }

    let change_set = ChangeSet::from_changes(text.len_chars(), changes);
    let ranges = targets
        .into_iter()
        .map(|(del_start, offset)| {
            Range::point(change_set.map_pos(del_start, Assoc::Before) + offset)
        })
        .collect();
    Transaction::new(change_set).with_selection(Selection::new(ranges, selection.primary_index()))
}

fn matching_close(open: char) -> char {
    match open {
        '{' => '}',
        '[' => ']',
        '(' => ')',
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &str, cursor: usize, ending: &str, unit: &str) -> (String, usize) {
        let mut rope = Rope::from_str(src);
        let tx = insert_newline(&rope, &Selection::point(cursor), ending, unit);
        tx.changes.apply(&mut rope);
        (rope.to_string(), tx.selection.unwrap().primary().head)
    }

    #[test]
    fn indents_after_opening_brackets_and_splits_pairs() {
        for (src, expected) in [
            ("void foo() {", "void foo() {\n    "),
            ("const arr = [", "const arr = [\n    "),
            ("call(", "call(\n    "),
        ] {
            let (out, caret) = run(src, src.len(), "\n", "    ");
            assert_eq!(out, expected, "{src}");
            assert_eq!(caret, out.len(), "{src}");
        }

        for (src, cursor, expected, caret_prefix) in [
            (
                "    if (ok) {}",
                13,
                "    if (ok) {\n        \n    }",
                "    if (ok) {\n        ",
            ),
            (
                "    if (ok) {  }",
                14,
                "    if (ok) {\n        \n    }",
                "    if (ok) {\n        ",
            ),
            (
                "  const a = []",
                13,
                "  const a = [\n    \n  ]",
                "  const a = [\n    ",
            ),
            (
                "  const a = [  ]",
                14,
                "  const a = [\n    \n  ]",
                "  const a = [\n    ",
            ),
            ("  call()", 7, "  call(\n    \n  )", "  call(\n    "),
            ("  call(  )", 8, "  call(\n    \n  )", "  call(\n    "),
        ] {
            let (out, caret) = run(
                src,
                cursor,
                "\n",
                if src.starts_with("    ") {
                    "    "
                } else {
                    "  "
                },
            );
            assert_eq!(out, expected, "{src}");
            assert_eq!(caret, caret_prefix.len(), "{src}");
        }
    }

    #[test]
    fn mismatched_pair_only_indents_and_preserves_plain_indent_and_crlf() {
        let (out, caret) = run("foo([)", 5, "\n", "  ");
        assert_eq!(out, "foo([\n  )");
        assert_eq!(caret, "foo([\n  ".len());

        let (out, caret) = run("  int x = 1;", 12, "\n", "  ");
        assert_eq!(out, "  int x = 1;\n  ");
        assert_eq!(caret, out.len());

        let (out, caret) = run("\tint main() {}", 13, "\r\n", "\t");
        assert_eq!(out, "\tint main() {\r\n\t\t\r\n\t}");
        assert_eq!(caret, "\tint main() {\r\n\t\t".len());
    }
}
