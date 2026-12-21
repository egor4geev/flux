//! Post-input hooks for regular character typing: inserting the text, auto-closing markup/JSX
//! tags synchronously, and triggering code completion.

use std::ops::Range as Utf16Range;

use flux_core::{EditKind, Selection, Transaction, edit};
use gpui::{Context, Window};

use crate::Editor;

/// Applies character input from `EntityInputHandler::replace_text_in_range`, then runs tag
/// auto-closing (when plain typing) or code completion.
pub(in crate::ui::view) fn replace_text(
    editor: &mut Editor,
    range_utf16: Option<Utf16Range<usize>>,
    new_text: &str,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    if editor.read_only {
        return;
    }
    let plain_typing = range_utf16.is_none() && editor.marked_range.is_none();
    let kind = if new_text.contains('\n') {
        EditKind::Other
    } else {
        EditKind::Insert
    };
    let tx = match editor.input_range(range_utf16) {
        Some(range) => {
            let text = editor.document.text();
            let end = range.start + new_text.chars().count();
            Transaction::change(text, [(range.start, range.end, Some(new_text.to_owned()))])
                .with_selection(Selection::point(end))
        }
        // Without an explicit range, we type at all cursors.
        None => edit::insert_text(
            editor.document.text(),
            editor.document.selection(),
            new_text,
        ),
    };
    editor.marked_range = None;
    editor.apply(tx, kind, cx);
    if plain_typing
        && let Some(auto_close) = crate::tag_close::auto_close(
            editor.document.text(),
            editor.document.selection(),
            new_text,
            editor.highlighter.syntax(),
        )
    {
        editor.apply(auto_close, EditKind::Other, cx);
    } else {
        crate::completion::typed(editor, new_text, window, cx);
    }
}
