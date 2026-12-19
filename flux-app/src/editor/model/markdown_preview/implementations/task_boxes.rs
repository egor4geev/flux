//! Toggling a task's box in its line: the edit.

use crate::base::markdown;
use crate::editor::model::markdown_preview::task;

/// The edit that toggles a task item's box on its line: the column (in characters) of the mark
/// inside `[ ]` and what replaces it.
pub(in crate::editor) fn task_toggle(line: &str) -> Option<(usize, &'static str)> {
    let trimmed = line.trim_start();
    let (_, rest) = markdown::list_marker(trimmed)?;
    task(rest)?;
    let open = line.len() - rest.len();
    let replacement = match line[open + 1..].chars().next()? {
        ' ' => "x",
        _ => " ",
    };
    Some((line[..open + 1].chars().count(), replacement))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_boxes_toggle_in_their_line() {
        assert_eq!(task_toggle("- [ ] todo"), Some((3, "x")));
        assert_eq!(task_toggle("  * [x] done"), Some((5, " ")));
        assert_eq!(task_toggle("1. [X] numbered"), Some((4, " ")));
        assert_eq!(task_toggle("- plain [ ] item"), None);
        assert_eq!(task_toggle("[ ] not a list"), None);
    }
}
