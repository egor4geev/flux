//! A session: asking the sources, filtering again, moving, confirming, closing.

use std::cell::Cell;

use flux_core::transaction::Operation;
use flux_core::{ChangeSet, EditKind, Selection};
use flux_lsp::lsp_types::request::{Completion, ResolveCompletionItem};
use flux_lsp::lsp_types::{
    CompletionContext, CompletionItem, CompletionParams, CompletionResponse, CompletionTriggerKind,
    TextDocumentIdentifier, TextDocumentPositionParams,
};
use flux_lsp::{Lines, RequestError, snippet};
use flux_syntax::language_for_path;
use gpui::{Context, ScrollStrategy, UniformListScrollHandle, Window};

use crate::base::motion::{self, Leaving};
use crate::base::{markdown, popup};
use crate::editor::Editor;
use crate::editor::ui::completion::{
    CompletionMenu, Ghost, Item, ItemEdit, ItemList, Mode, Origin, PendingEdits, Request, Session,
    Source, Target, accept, additional_transaction, documentation_blocks, query_at, query_groups,
    rank, word_start,
};

// --- Session ---

/// The servers a session asks: those of [`crate::editor::lsp::merged_servers`] that complete.
pub(in crate::editor::ui::completion) fn sources(editor: &Editor) -> Vec<Source> {
    crate::editor::lsp::merged_servers(editor, |capabilities| {
        capabilities.completion_provider.is_some()
    })
    .into_iter()
    .filter_map(|(server, uri)| {
        let options = server.capabilities()?.completion_provider.clone()?;
        Some(Source {
            server,
            uri,
            resolve_provider: options.resolve_provider == Some(true),
            triggers: options.trigger_characters.unwrap_or_default(),
        })
    })
    .collect()
}

pub(in crate::editor::ui::completion) fn invoked() -> CompletionContext {
    CompletionContext {
        trigger_kind: CompletionTriggerKind::INVOKED,
        trigger_character: None,
    }
}

pub(in crate::editor::ui::completion) fn session(editor: &Editor) -> Option<&Session> {
    editor.completion.as_ref()?.session.as_ref()
}

pub(in crate::editor::ui::completion) fn session_mut(editor: &mut Editor) -> Option<&mut Session> {
    editor.completion.as_mut()?.session.as_mut()
}

/// The menu is drawn: there are matches, and the word is on screen.
pub(in crate::editor::ui::completion) fn is_showing(editor: &Editor) -> bool {
    session(editor).is_some_and(|session| {
        !session.matches.is_empty() && popup::anchor(editor, session.word_start).is_some()
    })
}

/// Starts a session at the cursor (replacing the open one) and requests the items.
pub(in crate::editor::ui::completion) fn start(
    editor: &mut Editor,
    context: CompletionContext,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    let sources = sources(editor);
    if sources.is_empty() {
        return;
    }
    let selection = editor.document.selection().clone();
    let primary = selection.primary();
    if !primary.is_empty() {
        return;
    }
    let text = editor.document.text();
    let cursor = primary.head;
    let word_start = word_start(text, cursor);
    let session = Session {
        sources,
        word_start,
        before_start: word_start.checked_sub(1).map(|i| text.char(i)),
        query: text.slice(word_start..cursor).to_string(),
        list: None,
        request: None,
        matches: Vec::new(),
        selected: 0,
        scroll: UniformListScrollHandle::new(),
        selection,
        edited: false,
        foreign: false,
        details: None,
        next_list_id: 0,
        appeared: Cell::new(None),
        placed: Cell::new(None),
        _subscriptions: [
            cx.observe_self(refresh),
            cx.on_blur(&editor.focus_handle, window, |editor, _, cx| {
                close(editor, cx)
            }),
        ],
    };
    let menu = editor.completion.get_or_insert_with(|| CompletionMenu {
        session: None,
        leaving: None,
        pending: Vec::new(),
        next_pending: 0,
    });
    // A trigger character in an open session (`foo.`): the old menu fades out as the new one is
    // asked for.
    retire(menu, cx);
    menu.session = Some(session);
    request(editor, context, cx);
}

/// One server's answer.
type Answer = (usize, Result<Option<CompletionResponse>, RequestError>);

/// Requests the items at the cursor from the session's servers (a trigger character: from those
/// that have it); the answers replace the list as they come ([`receive`]).
pub(in crate::editor::ui::completion) fn request(
    editor: &mut Editor,
    context: CompletionContext,
    cx: &mut Context<Editor>,
) {
    let text = editor.document.text().clone();
    let cursor = editor.document.selection().primary().head;
    let Some(session) = session_mut(editor) else {
        return;
    };
    let trigger = context
        .trigger_character
        .as_deref()
        .and_then(|trigger| trigger.chars().next())
        .filter(|_| context.trigger_kind == CompletionTriggerKind::TRIGGER_CHARACTER);
    let position = flux_lsp::position::to_lsp(&text, cursor);
    let responses: Vec<_> = session
        .sources
        .iter()
        .enumerate()
        .filter(|(_, source)| trigger.is_none_or(|c| source.triggers(c)))
        .map(|(index, source)| {
            let params = CompletionParams {
                text_document_position: TextDocumentPositionParams {
                    text_document: TextDocumentIdentifier {
                        uri: source.uri.clone(),
                    },
                    position,
                },
                work_done_progress_params: Default::default(),
                partial_result_params: Default::default(),
                context: Some(context.clone()),
            };
            let response = source.server.request::<Completion>(params);
            async move { (index, response.await) }
        })
        .collect();
    let round = session.next_list_id;
    session.next_list_id += 1;
    let task = cx.spawn(async move |this, cx| {
        use futures::{FutureExt, StreamExt};
        let mut pending: futures::stream::FuturesUnordered<_> = responses.into_iter().collect();
        let mut deadline = cx
            .background_executor()
            .timer(crate::editor::lsp::MERGE_DEADLINE)
            .fuse();
        // Until the deadline the answers wait for each other; after it each goes at once.
        let mut waiting = true;
        let mut batch: Vec<Answer> = Vec::new();
        loop {
            futures::select_biased! {
                answer = pending.next() => match answer {
                    Some(answer) => batch.push(answer),
                    None => break,
                },
                _ = deadline => waiting = false,
            }
            if !waiting && !batch.is_empty() && !pending.is_empty() {
                let answers = std::mem::take(&mut batch);
                let delivered =
                    this.update(cx, |editor, cx| receive(editor, round, answers, false, cx));
                if delivered.is_err() {
                    return;
                }
            }
        }
        this.update(cx, |editor, cx| receive(editor, round, batch, true, cx))
            .ok();
    });
    session.request = Some(Request {
        origin: Origin::new(text),
        round,
        answers: Vec::new(),
        _task: task,
    });
}

/// Answers of the request `round`: with those before them they make the list (the main server's
/// items first). `last` — no more will come. Answers that failed (the document changed under the
/// request, the server failed) add nothing: with none at all the previous list stays, if there is
/// one; a failure is not worth a message while typing.
fn receive(
    editor: &mut Editor,
    round: u64,
    answers: Vec<Answer>,
    last: bool,
    cx: &mut Context<Editor>,
) {
    let Some(session) = session_mut(editor) else {
        return;
    };
    let Some(request) = session
        .request
        .as_mut()
        .filter(|request| request.round == round)
    else {
        return;
    };
    for (source, answer) in answers {
        match answer {
            Ok(Some(response)) => request.answers.push((source, response)),
            Ok(None) => request
                .answers
                .push((source, CompletionResponse::Array(Vec::new()))),
            Err(_) => {}
        }
    }
    let answered = !request.answers.is_empty();
    let mut answers = request.answers.clone();
    let origin = request.origin.clone();
    if last {
        session.request = None;
    }
    if !answered {
        if last && session.list.is_none() {
            close(editor, cx);
        }
        return;
    }
    answers.sort_by_key(|(source, _)| *source);
    let (items, incomplete) = flux_lsp::merge::completions(answers);
    let lines = Lines::new(&origin.text);
    let items = items
        .into_iter()
        .map(|(source, item)| {
            let resolved = !session.sources[source].resolve_provider;
            Item::new(item, source, &lines, resolved)
        })
        .collect();
    let id = session.next_list_id;
    session.next_list_id += 1;
    session.list = Some(ItemList {
        id,
        items,
        incomplete,
        origin,
    });
    refilter(editor, cx);
    cx.notify();
}

/// After every notify of the editor (an edit, a cursor movement, a blink): a cursor movement
/// without an edit ends the session; an edit changes the query, and the items are filtered again
/// (and requested again, if the list is incomplete).
pub(in crate::editor::ui::completion) fn refresh(editor: &mut Editor, cx: &mut Context<Editor>) {
    let selection = editor.document.selection();
    let Some(session) = editor
        .completion
        .as_mut()
        .and_then(|menu| menu.session.as_mut())
    else {
        return;
    };
    if !session.edited {
        if *selection != session.selection {
            close(editor, cx);
        }
        return;
    }
    if session.foreign {
        return close(editor, cx);
    }
    session.edited = false;
    session.selection = selection.clone();
    let query = query_at(
        editor.document.text(),
        selection,
        session.word_start,
        session.before_start,
    );
    let Some(query) = query else {
        return close(editor, cx);
    };
    if query == session.query {
        return;
    }
    session.query = query;
    if session.list.as_ref().is_some_and(|list| list.incomplete) {
        let context = CompletionContext {
            trigger_kind: CompletionTriggerKind::TRIGGER_FOR_INCOMPLETE_COMPLETIONS,
            trigger_character: None,
        };
        request(editor, context, cx);
    }
    refilter(editor, cx);
}

/// Filters and sorts the items by the query; selects the first match (or the preselected item
/// before anything is typed). With nothing left to show and nothing to wait for, the session ends.
fn refilter(editor: &mut Editor, cx: &mut Context<Editor>) {
    let text = editor.document.text();
    let cursor = editor.document.selection().primary().head;
    let Some(session) = editor
        .completion
        .as_mut()
        .and_then(|menu| menu.session.as_mut())
    else {
        return;
    };
    let Some(list) = &session.list else {
        return;
    };
    let groups = query_groups(list, text, cursor, session.word_start);
    session.matches = rank(&list.items, &groups);
    session.selected = if session.query.is_empty() {
        session
            .matches
            .iter()
            .position(|m| list.items[m.item].lsp.preselect == Some(true))
            .unwrap_or(0)
    } else {
        0
    };
    session
        .scroll
        .scroll_to_item(session.selected, ScrollStrategy::Top);
    if session.matches.is_empty() && !list.incomplete && session.request.is_none() {
        return close(editor, cx);
    }
    load_details(editor, cx);
}

/// Ends the session (accepted items keep waiting for their edits); its menu fades out.
pub(in crate::editor::ui::completion) fn close(editor: &mut Editor, cx: &mut Context<Editor>) {
    let Some(menu) = &mut editor.completion else {
        return;
    };
    if retire(menu, cx) {
        cx.notify();
    }
    if menu.pending.is_empty() && menu.leaving.is_none() {
        editor.completion = None;
    }
}

/// Takes the open session away; if its menu was drawn in the last frame, it becomes the one fading
/// out (dropped when its exit ends — it holds the whole list). False if there was no session.
fn retire(menu: &mut CompletionMenu, cx: &mut Context<Editor>) -> bool {
    let Some(session) = menu.session.take() else {
        return false;
    };
    let ghost = match (session.placed.get(), session.list) {
        (Some(placement), Some(list)) if motion::enabled() && !session.matches.is_empty() => {
            Ghost {
                list,
                matches: session.matches,
                selected: session.selected,
                scroll: session.scroll,
                placement,
            }
        }
        _ => return true,
    };
    menu.leaving = Some(Leaving::new(ghost));
    cx.spawn(async move |this, cx| {
        cx.background_executor()
            .timer(motion::EXIT.duration())
            .await;
        this.update(cx, |editor, _| forget_leaving(editor)).ok();
    })
    .detach();
    true
}

/// The exit of a closed menu has ended: it goes, and the state with it if nothing else is left.
fn forget_leaving(editor: &mut Editor) {
    let Some(menu) = &mut editor.completion else {
        return;
    };
    if menu.leaving.as_ref().is_some_and(Leaving::done) {
        menu.leaving = None;
    }
    if menu.session.is_none() && menu.pending.is_empty() && menu.leaving.is_none() {
        editor.completion = None;
    }
}

pub(in crate::editor::ui::completion) fn move_selection(
    editor: &mut Editor,
    delta: isize,
    wrap: bool,
    cx: &mut Context<Editor>,
) {
    let Some(session) = session_mut(editor) else {
        return;
    };
    let count = session.matches.len() as isize;
    if count == 0 {
        return;
    }
    let target = session.selected as isize + delta;
    let index = if wrap {
        target.rem_euclid(count)
    } else {
        target.clamp(0, count - 1)
    } as usize;
    let strategy = if index < session.selected {
        ScrollStrategy::Top
    } else {
        ScrollStrategy::Bottom
    };
    session.selected = index;
    session.scroll.scroll_to_item(index, strategy);
    load_details(editor, cx);
    cx.notify();
}

/// Resolves the selected item (if the server resolves lazily) and prepares its documentation for
/// the side panel, in the background.
fn load_details(editor: &mut Editor, cx: &mut Context<Editor>) {
    let language = editor.document.path().and_then(language_for_path);
    let Some(session) = session_mut(editor) else {
        return;
    };
    let Some(list) = &session.list else {
        return;
    };
    let Some(index) = session.matches.get(session.selected).map(|m| m.item) else {
        session.details = None;
        return;
    };
    let key = (list.id, index);
    let item = &list.items[index];
    if item.resolved && item.docs.is_some()
        || session.details.as_ref().is_some_and(|(at, _)| *at == key)
    {
        return;
    }
    let resolve = (!item.resolved).then(|| {
        session.sources[item.source]
            .server
            .request::<ResolveCompletionItem>(item.lsp.clone())
    });
    let current = item.lsp.clone();
    let scopes = markdown::scopes(cx);
    let task = cx.spawn(async move |this, cx| {
        let lsp = match resolve {
            Some(resolve) => resolve.await.unwrap_or(current),
            None => current,
        };
        let documentation = lsp.documentation.clone();
        let docs = cx
            .background_executor()
            .spawn(async move { documentation_blocks(documentation, language, &scopes) })
            .await;
        this.update(cx, |editor, cx| {
            let Some(session) = session_mut(editor) else {
                return;
            };
            session.details = None;
            let Some(list) = session.list.as_mut().filter(|list| list.id == key.0) else {
                return;
            };
            let item = &mut list.items[key.1];
            item.lsp = lsp;
            item.resolved = true;
            item.docs = Some(docs);
            cx.notify();
        })
        .ok();
    });
    session.details = Some((key, task));
}

/// Accepts the selected item: its edit at the cursor (and at the other cursors with the same word
/// around them) and its additional edits, as one undo step.
pub(in crate::editor::ui::completion) fn confirm(
    editor: &mut Editor,
    mode: Mode,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    let Some(menu) = &mut editor.completion else {
        return;
    };
    let Some(mut session) = menu.session.take() else {
        return;
    };
    // The accepted item's text takes the menu's place at once: no menu fades over it.
    menu.leaving = None;
    let (Some(list), Some(index)) = (
        session.list.take(),
        session.matches.get(session.selected).map(|m| m.item),
    ) else {
        return close(editor, cx);
    };
    let item = &list.items[index];
    let edit = ItemEdit::new(&item.lsp, &list.origin.text);
    let parsed = edit.snippet.then(|| snippet::parse(&edit.text));
    let additional = item
        .lsp
        .additional_text_edits
        .as_deref()
        .map(|edits| flux_lsp::edit::from_lsp(&list.origin.text, edits))
        .unwrap_or_default();
    let target = Target {
        text: editor.document.text(),
        selection: editor.document.selection(),
        word_start: session.word_start,
        origin: &list.origin,
        line_ending: editor.document.line_ending(),
    };
    let tx = accept(&edit, parsed, &additional, mode, &target);
    let command = item
        .lsp
        .command
        .as_ref()
        .map(|command| command.command.clone());
    // Edits may only arrive with the resolved item: they follow it.
    if !item.resolved && item.lsp.additional_text_edits.is_none() {
        let resolve = session.sources[item.source]
            .server
            .request::<ResolveCompletionItem>(item.lsp.clone());
        let id = menu.next_pending;
        menu.next_pending += 1;
        let task = cx.spawn(async move |this, cx| {
            let resolved = resolve.await.ok();
            this.update(cx, |editor, cx| apply_pending(editor, id, resolved, cx))
                .ok();
        });
        menu.pending.push(PendingEdits {
            id,
            origin: list.origin.clone(),
            _task: task,
        });
    }
    if menu.pending.is_empty() {
        editor.completion = None;
    }
    cx.notify();
    editor.apply(tx, EditKind::Other, cx);
    if command.as_deref() == Some("editor.action.triggerSuggest") {
        start(editor, invoked(), window, cx);
    }
}

/// The resolved item of an accepted completion: its additional edits, mapped through everything
/// typed since, as a separate undo step.
fn apply_pending(
    editor: &mut Editor,
    id: u64,
    resolved: Option<CompletionItem>,
    cx: &mut Context<Editor>,
) {
    let Some(menu) = &mut editor.completion else {
        return;
    };
    let Some(at) = menu.pending.iter().position(|pending| pending.id == id) else {
        return;
    };
    let pending = menu.pending.remove(at);
    if menu.pending.is_empty() && menu.session.is_none() && menu.leaving.is_none() {
        editor.completion = None;
    }
    let Some(edits) = resolved.and_then(|item| item.additional_text_edits) else {
        return;
    };
    let edits = flux_lsp::edit::from_lsp(&pending.origin.text, &edits);
    let tx = additional_transaction(
        editor.document.text(),
        &edits,
        &pending.origin,
        editor.document.line_ending(),
    );
    if let Some(tx) = tx {
        editor.apply(tx, EditKind::Other, cx);
    }
}

/// Every place the edit changes (in the text before it) touches a cursor of `selection`: typing,
/// Backspace, Delete, a paste at the cursors. Anything else ends the session.
pub(in crate::editor::ui::completion) fn at_cursors(
    changes: &ChangeSet,
    selection: &Selection,
) -> bool {
    let touches = |from: usize, to: usize| {
        selection
            .iter()
            .any(|range| from <= range.head && range.head <= to)
    };
    let mut old = 0;
    for op in changes.ops() {
        match op {
            Operation::Retain(n) => old += n,
            Operation::Delete(n) => {
                if !touches(old, old + n) {
                    return false;
                }
                old += n;
            }
            Operation::Insert(_) => {
                if !touches(old, old) {
                    return false;
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_core::Range as Cursor;

    #[test]
    fn only_edits_at_the_cursors_keep_the_session() {
        let selection = Selection::new(vec![Cursor::point(3), Cursor::point(9)], 1);
        let edit = |changes: Vec<(usize, usize, Option<&str>)>| {
            let changes = changes
                .into_iter()
                .map(|(from, to, text)| (from, to, text.map(str::to_string)));
            ChangeSet::from_changes(12, changes)
        };
        // Typing at both cursors, Backspace, Delete.
        assert!(at_cursors(
            &edit(vec![(3, 3, Some("x")), (9, 9, Some("x"))]),
            &selection
        ));
        assert!(at_cursors(&edit(vec![(8, 9, None)]), &selection));
        assert!(at_cursors(&edit(vec![(9, 10, None)]), &selection));
        // An undo that restores text elsewhere.
        assert!(!at_cursors(&edit(vec![(5, 5, Some("y"))]), &selection));
        assert!(!at_cursors(&edit(vec![(0, 2, None)]), &selection));
    }
}
