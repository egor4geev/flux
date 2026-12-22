use std::ops::Range;

use flux_core::Rope;

use crate::position::Lines;

/// Edits for one document as `(char range, new text)`: sorted by position, non-overlapping —
/// ready for `Transaction::change`. Server edits all refer to the original text. Insertions at the
/// same place keep the server's order; an edit overlapping the previous one is cut to start where
/// that one ends (the protocol forbids overlaps). The new text is as the server sent it (line
/// breaks included).
pub fn from_lsp(text: &Rope, edits: &[lsp_types::TextEdit]) -> Vec<(Range<usize>, String)> {
    let lines = Lines::new(text);
    let mut converted: Vec<(Range<usize>, String)> = edits
        .iter()
        .map(|edit| (lines.range_from_lsp(edit.range), edit.new_text.clone()))
        .collect();
    // Stable: equal starts keep the server's order.
    converted.sort_by_key(|(range, _)| range.start);
    let mut end = 0;
    for (range, _) in &mut converted {
        range.start = range.start.max(end);
        range.end = range.end.max(range.start);
        end = range.end;
    }
    converted
}

#[cfg(test)]
pub(in crate::model::edit) mod tests {
    use super::*;
    use lsp_types::{Position, TextEdit};

    pub(in crate::model::edit) fn edit(start: (u32, u32), end: (u32, u32), text: &str) -> TextEdit {
        TextEdit::new(
            lsp_types::Range::new(Position::new(start.0, start.1), Position::new(end.0, end.1)),
            text.to_string(),
        )
    }

    #[test]
    fn edits_are_sorted_with_inserts_in_server_order() {
        let text = Rope::from("let x = 1;\nlet y = 2;\n");
        let edits = [
            edit((1, 4), (1, 5), "z"),
            edit((0, 0), (0, 0), "a"),
            edit((0, 0), (0, 0), "b"),
            edit((0, 4), (0, 5), "w"),
        ];
        assert_eq!(
            from_lsp(&text, &edits),
            vec![
                (0..0, "a".to_string()),
                (0..0, "b".to_string()),
                (4..5, "w".to_string()),
                (15..16, "z".to_string()),
            ]
        );
    }

    #[test]
    fn overlapping_edits_are_cut() {
        let text = Rope::from("abcdef");
        let edits = [edit((0, 1), (0, 4), "X"), edit((0, 2), (0, 5), "Y")];
        assert_eq!(
            from_lsp(&text, &edits),
            vec![(1..4, "X".to_string()), (4..5, "Y".to_string())]
        );
    }

    #[test]
    fn edits_apply_as_a_transaction() {
        let text = Rope::from("fn  main(){\n}\n");
        let edits = from_lsp(
            &text,
            &[edit((0, 2), (0, 4), " "), edit((0, 10), (0, 10), " ")],
        );
        let tx = flux_core::Transaction::change(
            &text,
            edits.into_iter().map(|(r, t)| (r.start, r.end, Some(t))),
        );
        let mut result = text.clone();
        tx.changes.apply(&mut result);
        assert_eq!(result.to_string(), "fn main() {\n}\n");
    }
}
