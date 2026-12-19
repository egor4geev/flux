//! Whether a typed word is in a comment or a string, by the highlighting.

use flux_core::text::line_start;
use gpui::App;

use crate::base::theme::Theme;
use crate::editor::Editor;

/// The typed character at `pos - 1` is in a comment or a string (by the highlighting): words typed
/// there don't open the menu (trigger characters and ctrl-space still do).
pub(in crate::editor::ui::completion) fn in_comment_or_string(
    editor: &Editor,
    pos: usize,
    cx: &App,
) -> bool {
    let text = editor.document.text();
    let line = text.char_to_line(pos);
    let column = pos - line_start(text, line);
    let Some(spans) = editor
        .highlighter
        .highlight_lines(text, line..line + 1)
        .into_iter()
        .next()
    else {
        return false;
    };
    let theme = Theme::get(cx);
    let scope_at = |column: usize| {
        spans
            .iter()
            .find(|span| span.start <= column && column < span.end)
            .and_then(|span| theme.syntax.get(span.highlight.0))
            .map(|(scope, _)| scope.as_str())
    };
    // Right after an edit the tree may not cover the new character yet: then the one before it.
    let scope = column
        .checked_sub(1)
        .and_then(scope_at)
        .or_else(|| column.checked_sub(2).and_then(scope_at));
    scope.is_some_and(|scope| scope.starts_with("comment") || scope.starts_with("string"))
}
