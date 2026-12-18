//! Toggling a task's box in its line.

use gpui::Context;

use crate::base::markdown;
use crate::editor::Editor;
use crate::editor::ui::markdown_preview::task;

/// Toggles the box of the task on `line`: `[ ]` ↔ `[x]` in the text (one undo step).
pub(in crate::editor::ui::markdown_preview) fn toggle_task(
    editor: &mut Editor,
    line: usize,
    cx: &mut Context<Editor>,
) {
    let text = editor.document.text();
    if line >= text.len_lines() {
        return;
    }
    let Some((column, replacement)) = task_toggle(&text.line(line).to_string()) else {
        return;
    };
    let at = editor.position(line, column);
    let keep_scroll = editor.scroll;
    editor.replace_ranges(vec![(at..at + 1, replacement.to_string())], cx);
    // The box changes in place: the editor doesn't jump to its cursor.
    editor.autoscroll = None;
    editor.scroll = keep_scroll;
}

/// The edit that toggles a task item's box on its line: the column (in characters) of the mark
/// inside `[ ]` and what replaces it.
fn task_toggle(line: &str) -> Option<(usize, &'static str)> {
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
