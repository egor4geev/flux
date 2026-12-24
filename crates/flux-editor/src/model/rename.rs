//! Applying a server's edits: in texts, the span that differs; what the symbol is called and how many
//! places its name is in.

use std::ops::Range;

use flux_core::{ChangeSet, Rope};
use flux_lsp::lsp_types::{PrepareRenameResponse, TextEdit};
use flux_lsp::position;

use crate::api::NavTarget;
use crate::model::locations::in_files;
use crate::navigation::server_edits;
use flux_base::i18n::trn;

/// "5 places in 3 files".
pub fn places_note(targets: &[NavTarget]) -> String {
    let places = trn(targets.len(), "{n} place", "{n} places");
    format!("{places} {}", in_files(targets.iter()))
}

/// The name in the server's answer, which can be more than a word: `--accent`. `None`: the word at the
/// cursor is the name.
pub fn symbol_name(answer: PrepareRenameResponse, text: &Rope) -> Option<String> {
    match answer {
        PrepareRenameResponse::Range(range) => {
            let name = text.slice(position::range_from_lsp(text, range));
            Some(name.to_string())
        }
        PrepareRenameResponse::RangeWithPlaceholder { placeholder, .. } => Some(placeholder),
        PrepareRenameResponse::DefaultBehavior { .. } => None,
    }
}

/// Edits of the original text that the batches amount to, with the document's line endings. One
/// batch is used as it is; several are applied in turn to a copy, and the result becomes one
/// replacement of the span that differs — still one undo step.
pub fn document_edits(
    text: &Rope,
    batches: &[Vec<TextEdit>],
    line_ending: &str,
) -> Vec<(Range<usize>, String)> {
    if let [batch] = batches {
        return server_edits(text, batch, line_ending);
    }
    let mut result = text.clone();
    for batch in batches {
        let edits = server_edits(&result, batch, line_ending);
        let changes = edits
            .into_iter()
            .map(|(range, new)| (range.start, range.end, Some(new)));
        ChangeSet::from_changes(result.len_chars(), changes).apply(&mut result);
    }
    difference(text, &result).into_iter().collect()
}

/// The span where `new` differs from `old` (after the common start and before the common end),
/// and what `new` has there; `None` if the texts are equal.
pub fn difference(old: &Rope, new: &Rope) -> Option<(Range<usize>, String)> {
    let prefix = old
        .chars()
        .zip(new.chars())
        .take_while(|(a, b)| a == b)
        .count();
    if prefix == old.len_chars() && prefix == new.len_chars() {
        return None;
    }
    let room = old.len_chars().min(new.len_chars()) - prefix;
    let suffix = old
        .chars_at(old.len_chars())
        .reversed()
        .zip(new.chars_at(new.len_chars()).reversed())
        .take(room)
        .take_while(|(a, b)| a == b)
        .count();
    let changed = new.slice(prefix..new.len_chars() - suffix).to_string();
    Some((prefix..old.len_chars() - suffix, changed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_lsp::lsp_types::{self, Position};

    fn edit(line: u32, from: u32, to: u32, text: &str) -> TextEdit {
        TextEdit::new(
            lsp_types::Range::new(Position::new(line, from), Position::new(line, to)),
            text.to_string(),
        )
    }

    #[test]
    fn the_note_counts_places_and_files() {
        let place = |path: &str, line| NavTarget {
            path: path.into(),
            range: edit(line, 0, 3, "").range,
        };
        assert_eq!(places_note(&[place("a.rs", 1)]), "1 place in 1 file");
        let places = [
            place("a.rs", 1),
            place("b.rs", 1),
            place("a.rs", 4),
            place("c.rs", 1),
            place("c.rs", 9),
        ];
        assert_eq!(places_note(&places), "5 places in 3 files");
    }

    #[test]
    fn the_server_can_call_the_symbol_more_than_a_word() {
        let text = Rope::from_str("a {\n  --accent: red;\n}\n");
        let range = edit(1, 2, 10, "").range;
        let name = |answer| symbol_name(answer, &text);
        assert_eq!(
            name(PrepareRenameResponse::Range(range)).as_deref(),
            Some("--accent")
        );
        let placeholder = "accent".to_string();
        assert_eq!(
            name(PrepareRenameResponse::RangeWithPlaceholder { range, placeholder }).as_deref(),
            Some("accent")
        );
        let default_behavior = true;
        assert_eq!(
            name(PrepareRenameResponse::DefaultBehavior { default_behavior }),
            None
        );
    }

    #[test]
    fn batches_of_one_file_apply_in_turn_as_one_edit() {
        let text = Rope::from_str("fn total() { total }\nfn other() {}\n");
        // The second batch refers to the text after the first one.
        let batches = vec![
            vec![edit(0, 3, 8, "sum"), edit(0, 13, 18, "sum")],
            vec![edit(0, 0, 0, "pub "), edit(0, 14, 14, "()")],
        ];
        let edits = document_edits(&text, &batches, "\n");
        assert_eq!(edits.len(), 1);
        let mut result = text.clone();
        let changes = edits
            .into_iter()
            .map(|(range, new)| (range.start, range.end, Some(new)));
        ChangeSet::from_changes(text.len_chars(), changes).apply(&mut result);
        assert_eq!(
            result.to_string(),
            "pub fn sum() { sum() }\nfn other() {}\n"
        );
    }

    #[test]
    fn the_difference_is_the_changed_middle() {
        let diff = |a: &str, b: &str| difference(&Rope::from_str(a), &Rope::from_str(b));
        assert_eq!(diff("abc", "abc"), None);
        assert_eq!(
            diff("a total b", "a sum b"),
            Some((2..7, "sum".to_string()))
        );
        // A repeated letter at the edge is not counted twice.
        assert_eq!(diff("aa", "aaa"), Some((2..2, "a".to_string())));
        assert_eq!(diff("abc", ""), Some((0..3, String::new())));
    }
}
