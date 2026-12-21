//! Post-input hooks for regular character typing: inserting the text, auto-closing markup/JSX
//! tags synchronously, and triggering code completion.

use std::ops::Range as Utf16Range;

use flux_base::theme;
use flux_core::{EditKind, Selection, TextChange, Transaction, edit};
use gpui::{Context, Window};

use crate::Editor;

/// Handles Tab in the editor: advances to the next snippet tab stop when a snippet session is
/// active around the cursor, otherwise inserts indentation up to the next tab stop.
pub(in crate::ui::view) fn tab(editor: &mut Editor, cx: &mut Context<Editor>) {
    if let Some(mut session) = editor.snippet.take()
        && session.contains_selection(editor.document.selection())
        && let Some((next_selection, more)) = session.advance(editor.document.text().len_chars())
    {
        if more {
            editor.snippet = Some(session);
        }
        editor.set_selection(next_selection, cx);
        return;
    }
    editor.edit(EditKind::Insert, cx, |t, s| {
        edit::insert_tab(t, s, theme::TAB_WIDTH)
    });
}

/// Maps active snippet tab stops through text changes.
pub(in crate::ui::view) fn snippet_text_changed(editor: &mut Editor, changes: &[TextChange]) {
    let Some(session) = &mut editor.snippet else {
        return;
    };
    for change in changes {
        session.apply_changes(&change.changes);
    }
}

/// Handles Escape in the editor: leaves an active snippet session, or collapses multiple cursors
/// / non-empty selection to a single caret. Returns `false` if nothing was handled (propagate).
pub(in crate::ui::view) fn cancel(editor: &mut Editor, cx: &mut Context<Editor>) -> bool {
    if editor.snippet.take().is_some() {
        return true;
    }
    let selection = editor.document.selection();
    if selection.len() == 1 && selection.primary().is_empty() {
        return false;
    }
    let primary = selection.primary();
    let next = if selection.len() > 1 {
        Selection::from_range(primary)
    } else {
        Selection::point(primary.head)
    };
    editor.set_selection(next, cx);
    true
}

/// Drops an active snippet session when the caret leaves the current tab stop.
pub(in crate::ui::view) fn sync_snippet_selection(editor: &mut Editor) {
    if editor
        .snippet
        .as_ref()
        .is_some_and(|session| !session.contains_selection(editor.document.selection()))
    {
        editor.snippet = None;
    }
}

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
