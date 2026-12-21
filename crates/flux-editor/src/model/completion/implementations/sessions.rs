//! A session's decisions without a window: the context of an invoked request, trigger filtering,
//! and which edits keep it.

use flux_core::transaction::Operation;
use flux_core::{ChangeSet, Selection};
use flux_lsp::lsp_types::{CompletionContext, CompletionTriggerKind};

use crate::model::completion::is_word_char;

pub fn invoked() -> CompletionContext {
    CompletionContext {
        trigger_kind: CompletionTriggerKind::INVOKED,
        trigger_character: None,
    }
}

/// Whether `c` counts as a trigger character for a server declaring `triggers`.
///
/// Word characters (`a–z`, `A–Z`, `0–9`, `_`, etc.) are never treated as trigger characters even
/// when a helper server (such as `emmet-language-server`) lists them in `triggerCharacters`:
/// typing a word must follow the normal word-completion path across all servers instead of
/// restarting the session or filtering out the primary server.
pub fn is_trigger_character(triggers: &[String], c: char) -> bool {
    !is_word_char(c) && triggers.iter().any(|trigger| trigger.chars().eq([c]))
}

/// The non-word trigger character carried by `context`, if it is a `TRIGGER_CHARACTER` request.
fn trigger_character(context: &CompletionContext) -> Option<char> {
    if context.trigger_kind != CompletionTriggerKind::TRIGGER_CHARACTER {
        return None;
    }
    context
        .trigger_character
        .as_deref()
        .and_then(|trigger| trigger.chars().next())
        .filter(|c| !is_word_char(*c))
}

/// Normalizes a completion request context: a `TRIGGER_CHARACTER` carrying a word character falls
/// back to `INVOKED` so every server participates.
pub fn request_context(context: &CompletionContext) -> CompletionContext {
    if context.trigger_kind == CompletionTriggerKind::TRIGGER_CHARACTER
        && trigger_character(context).is_none()
    {
        invoked()
    } else {
        context.clone()
    }
}

/// Whether a server declaring `triggers` should be queried for `context`.
pub fn source_matches(triggers: &[String], context: &CompletionContext) -> bool {
    trigger_character(context).is_none_or(|c| is_trigger_character(triggers, c))
}

/// Every place the edit changes (in the text before it) touches a cursor of `selection`: typing,
/// Backspace, Delete, a paste at the cursors. Anything else ends the session.
pub fn at_cursors(changes: &ChangeSet, selection: &Selection) -> bool {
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

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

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

    #[test]
    fn word_char_triggers_from_helper_server_do_not_restart_or_narrow_requests() {
        // Primary HTML server + secondary emmet server whose triggerCharacters include a-z and 0-9.
        let html_triggers = strings(&["<", "\"", "'", "/", "="]);
        let emmet_triggers = strings(&[
            ">", "*", "+", ".", ":", "a", "d", "i", "v", "A", "Z", "0", "3", "9",
        ]);
        let servers: [&[String]; 2] = [&html_triggers, &emmet_triggers];
        let matched = |ctx: &CompletionContext| -> Vec<usize> {
            servers
                .iter()
                .enumerate()
                .filter(|(_, triggers)| source_matches(triggers, ctx))
                .map(|(index, _)| index)
                .collect()
        };

        // Letters and digits are never treated as triggers even when emmet declares them.
        for c in ['a', 'd', 'i', 'v', 'A', 'Z', '0', '3', '9'] {
            assert!(
                !servers
                    .iter()
                    .any(|triggers| is_trigger_character(triggers, c)),
                "word char {c:?} must not trigger a session restart"
            );
        }

        // Punctuation triggers still work and target only the servers that declare them.
        assert!(is_trigger_character(&html_triggers, '<'));
        assert!(!is_trigger_character(&emmet_triggers, '<'));
        let open_tag = CompletionContext {
            trigger_kind: CompletionTriggerKind::TRIGGER_CHARACTER,
            trigger_character: Some("<".into()),
        };
        assert_eq!(matched(&open_tag), vec![0]);

        assert!(is_trigger_character(&emmet_triggers, '>'));
        assert!(is_trigger_character(&emmet_triggers, '*'));
        let child_op = CompletionContext {
            trigger_kind: CompletionTriggerKind::TRIGGER_CHARACTER,
            trigger_character: Some(">".into()),
        };
        assert_eq!(matched(&child_op), vec![1]);

        // Invoked and incomplete follow-up requests always ask both primary and helper servers.
        assert_eq!(matched(&invoked()), vec![0, 1]);
        let incomplete = CompletionContext {
            trigger_kind: CompletionTriggerKind::TRIGGER_FOR_INCOMPLETE_COMPLETIONS,
            trigger_character: None,
        };
        assert_eq!(matched(&incomplete), vec![0, 1]);

        // Even if a word character somehow reaches request_context as TRIGGER_CHARACTER, it
        // normalizes to INVOKED and queries all servers.
        let word_trigger = CompletionContext {
            trigger_kind: CompletionTriggerKind::TRIGGER_CHARACTER,
            trigger_character: Some("d".into()),
        };
        assert_eq!(trigger_character(&word_trigger), None);
        assert_eq!(request_context(&word_trigger), invoked());
        assert_eq!(matched(&word_trigger), vec![0, 1]);
    }
}
