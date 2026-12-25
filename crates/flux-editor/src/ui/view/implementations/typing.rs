//! Editing helpers for typing, auto-pairs, smart indentation, tag auto-closing, and comments.

use std::ops::Range as Utf16Range;

use flux_base::theme;
use flux_core::{EditKind, Selection, TextChange, Transaction, edit};
use gpui::prelude::*;
use gpui::{Context, Div, Window};

use crate::Editor;
use crate::model::comment::{active_language_name, comment_syntax};
use crate::model::completion::detect_indent_unit;
use crate::ui::view::{Backspace, Newline, Tab, ToggleBlockComment, ToggleLineComment};

/// Registers typing/indentation/comment actions on the editor root element.
pub(in crate::ui::view) fn actions(root: Div, cx: &mut Context<Editor>) -> Div {
    root.on_action(cx.listener(|this, _: &Backspace, _, cx| backspace(this, cx)))
        .on_action(cx.listener(|this, _: &Newline, _, cx| newline(this, cx)))
        .on_action(cx.listener(|this, _: &Tab, _, cx| tab(this, cx)))
        .on_action(cx.listener(|this, _: &ToggleLineComment, _, cx| toggle_line_comment(this, cx)))
        .on_action(
            cx.listener(|this, _: &ToggleBlockComment, _, cx| toggle_block_comment(this, cx)),
        )
}

/// Handles Backspace: deletes an empty auto-closed pair in one step on code editors when
/// “Close brackets and quotes” is enabled, otherwise deletes backward by grapheme.
pub(in crate::ui::view) fn backspace(editor: &mut Editor, cx: &mut Context<Editor>) {
    if editor.message.is_none() && flux_base::settings::editor(cx).close_brackets_and_quotes {
        let lang = current_language(editor);
        if let Some(tx) = crate::pairs::delete_pair(
            editor.document.text(),
            editor.document.selection(),
            lang.as_deref(),
        ) {
            editor.apply(tx, EditKind::Delete, cx);
            return;
        }
    }
    editor.edit(EditKind::Delete, cx, edit::delete_backward);
}

/// Handles Enter: indents after `{`, `[`, `(` (and splits empty pairs onto three lines) in code
/// editors; keeps the current line's indentation in commit message fields and ordinary lines.
pub(in crate::ui::view) fn newline(editor: &mut Editor, cx: &mut Context<Editor>) {
    let ending = editor.document.line_ending();
    if editor.message.is_some() {
        editor.edit(EditKind::Other, cx, |t, s| {
            edit::insert_newline(t, s, ending)
        });
        return;
    }
    let indent_unit = detect_indent_unit(editor.document.text(), theme::TAB_WIDTH);
    editor.edit(EditKind::Other, cx, |t, s| {
        crate::pairs::insert_newline(t, s, ending, &indent_unit)
    });
}

/// Handles `⌘/`: toggles line comments for the active language (or injection layer).
pub(in crate::ui::view) fn toggle_line_comment(editor: &mut Editor, cx: &mut Context<Editor>) {
    if editor.message.is_some() {
        return;
    }
    let lang = current_language(editor);
    if let Some(tx) = crate::comment::toggle_line_comment(
        editor.document.text(),
        editor.document.selection(),
        lang.as_deref(),
        editor.highlighter.syntax(),
    ) {
        editor.apply(tx, EditKind::Other, cx);
    }
}

/// Handles `⌥⌘/`: toggles block comments for the active language (or injection layer).
pub(in crate::ui::view) fn toggle_block_comment(editor: &mut Editor, cx: &mut Context<Editor>) {
    if editor.message.is_some() {
        return;
    }
    let lang = current_language(editor);
    let syntax = comment_syntax(lang.as_deref());
    if let Some(tx) = crate::comment::toggle_block_comment(
        editor.document.text(),
        editor.document.selection(),
        syntax,
    ) {
        editor.apply(tx, EditKind::Other, cx);
    }
}

fn current_language(editor: &Editor) -> Option<String> {
    let text = editor.document.text();
    let head = editor
        .document
        .selection()
        .primary()
        .head
        .min(text.len_chars());
    let byte = text.char_to_byte(head);
    active_language_name(
        editor.highlighter.language_name(),
        editor.highlighter.syntax(),
        byte,
    )
    .map(str::to_string)
}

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

/// Applies character input from `EntityInputHandler::replace_text_in_range`, running bracket/quote
/// auto-pairing and markup/JSX tag auto-closing (when plain typing), then code completion.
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
    if plain_typing
        && editor.message.is_none()
        && flux_base::settings::editor(cx).close_brackets_and_quotes
    {
        let lang = current_language(editor);
        if let Some(pair_tx) = crate::pairs::type_pair(
            editor.document.text(),
            editor.document.selection(),
            new_text,
            lang.as_deref(),
            editor.highlighter.syntax(),
        ) {
            editor.marked_range = None;
            editor.apply(pair_tx, EditKind::Other, cx);
            crate::completion::typed(editor, new_text, window, cx);
            return;
        }
    }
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
