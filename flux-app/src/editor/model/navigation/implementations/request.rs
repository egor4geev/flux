use flux_lsp::lsp_types::{TextDocumentIdentifier, TextDocumentPositionParams};
use flux_lsp::position;
use gpui::Context;

use crate::editor::model::navigation::Request;
use crate::i18n::tr;
use crate::workspace::Workspace;

impl Request {
    /// The active document on its language server; otherwise the status bar says why not.
    pub(in crate::editor::model::navigation) fn active(
        workspace: &mut Workspace,
        cx: &mut Context<Workspace>,
    ) -> Option<Self> {
        let editor = workspace.active_editor()?;
        let found = {
            let state = editor.read(cx);
            match crate::editor::lsp::document_server(state) {
                Some((server, uri)) => {
                    let text = state.document.text();
                    let cursor = state.document.selection().primary().head;
                    Ok((server, uri, cursor, position::to_lsp(text, cursor)))
                }
                None => Err(workspace
                    .lsp
                    .read(cx)
                    .waiting(editor.entity_id())
                    .unwrap_or_else(|| tr("No language server for this file").to_string())),
            }
        };
        match found {
            Ok((server, uri, cursor, position)) => Some(Self {
                editor,
                server,
                uri,
                cursor,
                position,
            }),
            Err(message) => {
                workspace.show_message(message.into(), cx);
                None
            }
        }
    }

    pub fn position_params(&self) -> TextDocumentPositionParams {
        TextDocumentPositionParams {
            text_document: self.document(),
            position: self.position,
        }
    }

    pub(in crate::editor::model::navigation) fn document(&self) -> TextDocumentIdentifier {
        TextDocumentIdentifier {
            uri: self.uri.clone(),
        }
    }
}
