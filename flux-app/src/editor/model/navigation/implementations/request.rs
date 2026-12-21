use flux_lsp::lsp_types::{TextDocumentIdentifier, TextDocumentPositionParams};
use flux_lsp::position;
use gpui::{App, Entity};

use crate::editor::Editor;
use crate::editor::lsp::LspStore;
use crate::editor::model::navigation::Request;
use crate::i18n::tr;

impl Request {
    /// The document on its language server; otherwise why not (for the status bar).
    pub fn from_editor(editor: Entity<Editor>, lsp: &LspStore, cx: &App) -> Result<Self, String> {
        let state = editor.read(cx);
        match crate::editor::lsp::document_server(state) {
            Some((server, uri)) => {
                let text = state.document.text();
                let cursor = state.document.selection().primary().head;
                Ok(Self {
                    editor,
                    server,
                    uri,
                    cursor,
                    position: position::to_lsp(text, cursor),
                })
            }
            None => Err(lsp
                .waiting(editor.entity_id())
                .unwrap_or_else(|| tr("No language server for this file").to_string())),
        }
    }

    pub fn position_params(&self) -> TextDocumentPositionParams {
        TextDocumentPositionParams {
            text_document: self.document(),
            position: self.position,
        }
    }

    pub fn document(&self) -> TextDocumentIdentifier {
        TextDocumentIdentifier {
            uri: self.uri.clone(),
        }
    }
}
