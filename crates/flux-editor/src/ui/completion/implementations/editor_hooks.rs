//! What the editor tells the menu: edits, typing, the key context, the actions.

use flux_core::{Assoc, TextChange};
use flux_lsp::lsp_types::{CompletionContext, CompletionTriggerKind};
use gpui::prelude::*;
use gpui::{Context, Div, KeyContext, Window};

use crate::Editor;
use crate::model::completion::{Mode, at_cursors, invoked, is_word_char, word_start};
use crate::ui::completion::{
    ConfirmInsert, ConfirmReplace, Dismiss, MAX_VISIBLE_ROWS, SelectNext, SelectNextPage,
    SelectPrevious, SelectPreviousPage, ShowCompletions, close, confirm, in_comment_or_string,
    is_showing, move_selection, session, sources, start,
};

// --- Hooks from the editor ---

/// From `Editor::text_changed`: positions follow the edit; the next refresh refilters.
pub fn text_changed(editor: &mut Editor, changes: &[TextChange]) {
    let Some(menu) = &mut editor.completion else {
        return;
    };
    for change in changes {
        if let Some(session) = &mut menu.session {
            session.edited = true;
            if !at_cursors(&change.changes, &session.selection) {
                session.foreign = true;
            }
            session.selection = session.selection.map(&change.changes);
            session.word_start = change.changes.map_pos(session.word_start, Assoc::Before);
            let origins = session.list.iter_mut().map(|list| &mut list.origin).chain(
                session
                    .request
                    .iter_mut()
                    .map(|request| &mut request.origin),
            );
            for origin in origins {
                origin.changes.push(change.changes.clone());
            }
        }
        for pending in &mut menu.pending {
            pending.origin.changes.push(change.changes.clone());
        }
    }
}

/// From `replace_text_in_range`, after the typed text is in: a non-word trigger character starts a
/// new session, the first character of a word starts one if there is none. Filtering by the rest of
/// the word happens on refresh (word characters listed in a helper server's `triggerCharacters` do
/// not restart the session).
pub fn typed(editor: &mut Editor, text: &str, window: &mut Window, cx: &mut Context<Editor>) {
    let Some(last) = text.chars().last() else {
        return;
    };
    let sources = sources(editor);
    if sources.is_empty() {
        return;
    }
    let primary = editor.document.selection().primary();
    if !primary.is_empty() {
        return;
    }
    let trigger = sources.iter().any(|source| source.triggers(last));
    if trigger {
        let context = CompletionContext {
            trigger_kind: CompletionTriggerKind::TRIGGER_CHARACTER,
            trigger_character: Some(last.to_string()),
        };
        return start(editor, context, window, cx);
    }
    if session(editor).is_some() || !is_word_char(last) {
        return;
    }
    let cursor = primary.head;
    // Only when a word begins: all of it came with this input.
    if cursor - word_start(editor.document.text(), cursor) > text.chars().count() {
        return;
    }
    if in_comment_or_string(editor, cursor, cx) {
        return;
    }
    start(editor, invoked(), window, cx);
}

/// Adds `showing_completions` to the editor's key context while the menu shows.
pub fn extend_key_context(editor: &Editor, context: &mut KeyContext) {
    if is_showing(editor) {
        context.add("showing_completions");
    }
}

/// Registers the editor actions: ctrl-space always, the menu's keys only while it shows (so the
/// command palette doesn't list them).
pub fn actions(root: Div, editor: &Editor, cx: &mut Context<Editor>) -> Div {
    let root =
        root.on_action(cx.listener(|editor, _: &ShowCompletions, window, cx| {
            start(editor, invoked(), window, cx)
        }));
    if !is_showing(editor) {
        return root;
    }
    let page = MAX_VISIBLE_ROWS as isize - 1;
    root.on_action(cx.listener(|editor, _: &SelectNext, _, cx| move_selection(editor, 1, true, cx)))
        .on_action(
            cx.listener(|editor, _: &SelectPrevious, _, cx| move_selection(editor, -1, true, cx)),
        )
        .on_action(cx.listener(move |editor, _: &SelectNextPage, _, cx| {
            move_selection(editor, page, false, cx)
        }))
        .on_action(cx.listener(move |editor, _: &SelectPreviousPage, _, cx| {
            move_selection(editor, -page, false, cx)
        }))
        .on_action(cx.listener(|editor, _: &ConfirmInsert, window, cx| {
            confirm(editor, Mode::Insert, window, cx)
        }))
        .on_action(cx.listener(|editor, _: &ConfirmReplace, window, cx| {
            confirm(editor, Mode::Replace, window, cx)
        }))
        .on_action(cx.listener(|editor, _: &Dismiss, _, cx| close(editor, cx)))
}
