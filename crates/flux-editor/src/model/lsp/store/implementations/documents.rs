//! The documents the servers know: opening and closing them, the server of a document.

use std::path::Path;
use std::time::Duration;

use flux_lsp::lsp_types::notification::{DidCloseTextDocument, DidOpenTextDocument};
use flux_lsp::lsp_types::{
    DidCloseTextDocumentParams, DidOpenTextDocumentParams, ServerCapabilities,
    TextDocumentIdentifier, TextDocumentItem, Uri,
};
use flux_lsp::{LanguageServer, position, sync};
use gpui::{App, Context, Entity};

use crate::model::lsp::store::{LspDocument, LspStore, Server};
use crate::{Editor, diagnostics};

/// Sends `didOpen` for the editor's document and attaches it to the server (in rank order among
/// the document's servers), with the problems the server already told of.
pub(in crate::model::lsp::store) fn open_document(
    server: &mut Server,
    editor: &Entity<Editor>,
    rank: usize,
    secondary: bool,
    cx: &mut Context<LspStore>,
) {
    let Some(handle) = server.handle.clone() else {
        return;
    };
    let capabilities = handle.capabilities().unwrap_or_default();
    let sync = sync::change_kind(&capabilities);
    let save = sync::save_include_text(&capabilities);
    let server_id = server.id;
    let reports = &server.reports;
    editor.update(cx, |editor, cx| {
        let Some(path) = editor.document.path().map(Path::to_path_buf) else {
            return;
        };
        if editor.lsp.iter().any(|doc| doc.server_id == server_id) {
            return;
        }
        let uri = position::uri_from_path(&path);
        handle.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: uri.clone(),
                language_id: flux_base::contributions::lsp_language_id(&path, cx),
                version: 0,
                text: editor.document.text().to_string(),
            },
        });
        let at = editor.lsp.partition_point(|doc| doc.rank <= rank);
        editor.lsp.insert(
            at,
            LspDocument {
                server_id,
                server: handle,
                uri,
                version: 0,
                rank,
                secondary,
                sync,
                save,
            },
        );
        if let Some(report) = reports.get(&path) {
            let published = diagnostics::from_lsp(editor.document.text(), &report.published);
            let pulled = diagnostics::from_lsp(editor.document.text(), &report.pulled);
            editor.diagnostics.set(server_id, published);
            editor.diagnostics.set_pulled(server_id, pulled);
            cx.notify();
        }
    });
}

/// Sends `didOpen` for the background documents the server doesn't have yet (it was starting).
pub(in crate::model::lsp::store) fn open_background_documents(server: &mut Server, cx: &App) {
    let Some(handle) = server.handle.clone() else {
        return;
    };
    for doc in server.background.iter_mut().filter(|doc| !doc.opened) {
        let Ok(text) = std::fs::read_to_string(&doc.path) else {
            continue;
        };
        handle.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: doc.uri.clone(),
                language_id: flux_base::contributions::lsp_language_id(&doc.path, cx),
                version: 0,
                text,
            },
        });
        doc.opened = true;
        doc.version = 0;
    }
}

/// Sends `didClose` for the editor's document to all its servers and detaches it.
pub(in crate::model::lsp::store) fn close_documents(editor: &mut Editor) {
    for document in editor.lsp.drain(..) {
        document
            .server
            .notify::<DidCloseTextDocument>(DidCloseTextDocumentParams {
                text_document: TextDocumentIdentifier { uri: document.uri },
            });
    }
}

/// The main server of the editor's document and the document's URI, if the document is open on
/// it (while pyright is being installed, ruff alone is no substitute: completion, hover, and
/// navigation wait).
pub fn document_server(editor: &Editor) -> Option<(LanguageServer, Uri)> {
    let doc = editor.lsp.first().filter(|doc| doc.rank == 0)?;
    Some((doc.server.clone(), doc.uri.clone()))
}

/// How long the answers of a document's servers to one request (completion, hover) are waited for
/// together: what has come by then shows, what comes later joins it (plugin API 0.4).
pub const MERGE_DEADLINE: Duration = Duration::from_millis(300);

/// The servers whose answers make one for the editor's document (completion, hover): the main one
/// (if the document is open on it) and the helpers (`LspDocument::secondary`) — whose
/// capabilities fit — in rank order. Navigation, rename and signature help stay with the main
/// server ([`document_server`]).
pub fn merged_servers(
    editor: &Editor,
    fits: impl Fn(&ServerCapabilities) -> bool,
) -> Vec<(LanguageServer, Uri)> {
    editor
        .lsp
        .iter()
        .filter(|doc| doc.rank == 0 || doc.secondary)
        .filter(|doc| {
            doc.server
                .capabilities()
                .is_some_and(|capabilities| fits(&capabilities))
        })
        .map(|doc| (doc.server.clone(), doc.uri.clone()))
        .collect()
}

/// The first of the document's servers whose capabilities fit (formatting: ruff for Python).
pub fn document_server_with(
    editor: &Editor,
    fits: impl Fn(&ServerCapabilities) -> bool,
) -> Option<(LanguageServer, Uri)> {
    let doc = editor.lsp.iter().find(|doc| {
        doc.server
            .capabilities()
            .is_some_and(|capabilities| fits(&capabilities))
    })?;
    Some((doc.server.clone(), doc.uri.clone()))
}

/// Version of the document on its main server: it changes with every edit, so a request can
/// tell whether its answer is about the current text.
pub fn document_version(editor: &Editor) -> Option<i32> {
    editor.lsp.first().map(|doc| doc.version)
}
