//! A session's decisions without a window: the context of an invoked request, which edits keep it.

use flux_core::transaction::Operation;
use flux_core::{ChangeSet, Selection};
use flux_lsp::lsp_types::{CompletionContext, CompletionTriggerKind};

pub(in crate::editor) fn invoked() -> CompletionContext {
    CompletionContext {
        trigger_kind: CompletionTriggerKind::INVOKED,
        trigger_character: None,
    }
}

/// Every place the edit changes (in the text before it) touches a cursor of `selection`: typing,
/// Backspace, Delete, a paste at the cursors. Anything else ends the session.
pub(in crate::editor) fn at_cursors(changes: &ChangeSet, selection: &Selection) -> bool {
    let touches = |from: usize, to: usize| {
        selection
            .iter()
            .any(|range| from <= range.head && range.head <= to)
    };
    let mut old = 0;
    for op in changes.ops() {
        match op {
            Operation::Retain(n) => old += n,
            Operation::Delete(n) => {
                if !touches(old, old + n) {
                    return false;
                }
                old += n;
            }
            Operation::Insert(_) => {
                if !touches(old, old) {
                    return false;
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_core::Range as Cursor;

    #[test]
    fn only_edits_at_the_cursors_keep_the_session() {
        let selection = Selection::new(vec![Cursor::point(3), Cursor::point(9)], 1);
        let edit = |changes: Vec<(usize, usize, Option<&str>)>| {
            let changes = changes
                .into_iter()
                .map(|(from, to, text)| (from, to, text.map(str::to_string)));
            ChangeSet::from_changes(12, changes)
        };
        // Typing at both cursors, Backspace, Delete.
        assert!(at_cursors(
            &edit(vec![(3, 3, Some("x")), (9, 9, Some("x"))]),
            &selection
        ));
        assert!(at_cursors(&edit(vec![(8, 9, None)]), &selection));
        assert!(at_cursors(&edit(vec![(9, 10, None)]), &selection));
        // An undo that restores text elsewhere.
        assert!(!at_cursors(&edit(vec![(5, 5, Some("y"))]), &selection));
        assert!(!at_cursors(&edit(vec![(0, 2, None)]), &selection));
    }
}
