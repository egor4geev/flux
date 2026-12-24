//! Helpers of the viewer: the caret's line, a text replaced whole.

use gpui::{App, Entity};

use crate::Editor;

pub(in crate::ui::diff) fn cursor_line(editor: &Entity<Editor>, cx: &App) -> usize {
    let editor = editor.read(cx);
    let text = editor.document.text();
    text.char_to_line(editor.document.selection().primary().head)
}

/// Replaces a read-only editor's whole text, keeping its scroll.
pub(in crate::ui::diff) fn replace_text(editor: &Entity<Editor>, text: &str, cx: &mut App) {
    editor.update(cx, |editor, cx| {
        let scroll = editor.scroll;
        let read_only = editor.read_only;
        editor.read_only = false;
        let end = editor.document.text().len_chars();
        editor.replace_ranges(vec![(0..end, text.to_string())], cx);
        editor.read_only = read_only;
        editor.scroll = scroll;
        editor.autoscroll = None;
    });
}
