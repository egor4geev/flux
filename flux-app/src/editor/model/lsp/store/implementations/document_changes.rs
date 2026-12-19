//! Telling the servers what happened to a document: edits, saves, a new path.

use flux_core::TextChange;
use flux_lsp::lsp_types::notification::{DidChangeTextDocument, DidSaveTextDocument};
use flux_lsp::lsp_types::{
    DidChangeTextDocumentParams, DidSaveTextDocumentParams, TextDocumentContentChangeEvent,
    TextDocumentIdentifier, TextDocumentSyncKind, VersionedTextDocumentIdentifier,
};
use flux_lsp::sync;
use gpui::Context;

use crate::editor::Editor;
use crate::editor::model::lsp::store::close_documents;

/// From `Editor::text_changed`: sends `didChange` to every server of the document right away, so
/// that a request made in the same update already sees the edit.
pub fn text_changed(editor: &mut Editor, changes: &[TextChange]) {
    let mut incremental: Option<Vec<TextDocumentContentChangeEvent>> = None;
    let mut full: Option<TextDocumentContentChangeEvent> = None;
    for index in 0..editor.lsp.len() {
        let content_changes = match editor.lsp[index].sync {
            TextDocumentSyncKind::FULL => {
                vec![
                    full.get_or_insert_with(|| sync::full_change(editor.document.text()))
                        .clone(),
                ]
            }
            TextDocumentSyncKind::INCREMENTAL => incremental
                .get_or_insert_with(|| changes.iter().flat_map(sync::incremental_changes).collect())
                .clone(),
            _ => continue,
        };
        if content_changes.is_empty() {
            continue;
        }
        let doc = &mut editor.lsp[index];
        doc.version += 1;
        doc.server
            .notify::<DidChangeTextDocument>(DidChangeTextDocumentParams {
                text_document: VersionedTextDocumentIdentifier {
                    uri: doc.uri.clone(),
                    version: doc.version,
                },
                content_changes,
            });
    }
}

/// From `Editor::text_changed`, after [`text_changed`]: the servers that pull diagnostics (LSP
/// 3.17) are asked again once typing pauses — through the store, after the editor's update.
pub fn schedule_pull(editor: &Editor, cx: &mut Context<Editor>) {
    let ids: Vec<u64> = editor
        .lsp
        .iter()
        .filter(|doc| doc.server.pulls_diagnostics())
        .map(|doc| doc.server_id)
        .collect();
    let (Some(store), Some(path)) = (editor.lsp_store.clone(), editor.document.path()) else {
        return;
    };
    if ids.is_empty() {
        return;
    }
    let path = path.to_path_buf();
    cx.defer(move |cx| {
        store
            .update(cx, |store, cx| store.edited(&ids, &path, cx))
            .ok();
    });
}

/// From `Editor::save_now` after a successful write.
pub fn saved(editor: &Editor) {
    for doc in &editor.lsp {
        let Some(include_text) = doc.save else {
            continue;
        };
        let text = include_text.then(|| editor.document.text().to_string());
        doc.server
            .notify::<DidSaveTextDocument>(DidSaveTextDocumentParams {
                text_document: TextDocumentIdentifier {
                    uri: doc.uri.clone(),
                },
                text,
            });
    }
}

/// From `Editor::set_path`: the document moved (Save As, rename in the tree). It is closed under the
/// old path right away and opened under the new one — maybe on another server — once the editor's
/// update is over.
pub fn path_changed(editor: &mut Editor, cx: &mut Context<Editor>) {
    close_documents(editor);
    editor.diagnostics.clear();
    let Some(store) = editor.lsp_store.clone() else {
        return;
    };
    let editor = cx.entity();
    cx.defer(move |cx| {
        store
            .update(cx, |store, cx| store.register(&editor, cx))
            .ok();
    });
}
