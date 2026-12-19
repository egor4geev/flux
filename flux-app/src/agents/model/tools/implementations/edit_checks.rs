use std::fmt::Write as _;

use crate::agents::model::tools::Problem;

const MAX_NEW_ERRORS: usize = 20;

/// The note for Claude: the errors of `after` that `before` didn't have (by message and origin,
/// counted — positions move with the edit); `None` without new ones.
pub(in crate::agents) fn new_errors_note(
    shown_path: &str,
    before: &[Problem],
    after: &[Problem],
) -> Option<String> {
    let mut old: Vec<(&str, Option<&str>)> = before
        .iter()
        .map(|problem| (problem.message.as_str(), problem.origin.as_deref()))
        .collect();
    let mut new = Vec::new();
    for problem in after {
        let key = (problem.message.as_str(), problem.origin.as_deref());
        match old.iter().position(|known| *known == key) {
            Some(at) => {
                old.remove(at);
            }
            None => new.push(problem),
        }
    }
    if new.is_empty() {
        return None;
    }
    let count = new.len();
    let mut note = format!(
        "Flux: the language server now reports {count} new error{} in {shown_path} after this edit:\n",
        if count == 1 { "" } else { "s" }
    );
    for problem in new.iter().take(MAX_NEW_ERRORS) {
        let _ = writeln!(note, "- {}", problem.line());
    }
    if count > MAX_NEW_ERRORS {
        let _ = writeln!(note, "… {} more", count - MAX_NEW_ERRORS);
    }
    let older = after.len() - count;
    if older > 0 {
        let _ = writeln!(
            note,
            "({older} other error{} in the file {} there before the edit.)",
            if older == 1 { "" } else { "s" },
            if older == 1 { "was" } else { "were" }
        );
    }
    Some(note)
}
