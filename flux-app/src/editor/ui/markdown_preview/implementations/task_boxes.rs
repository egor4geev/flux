//! Toggling a task's box in its line.

use gpui::Context;

use crate::editor::Editor;
use crate::editor::model::markdown_preview::task_toggle;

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
