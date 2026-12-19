//! Hover requests to the document's language servers.

use flux_lsp::LanguageServer;
use flux_lsp::lsp_types::request::HoverRequest;
use flux_lsp::lsp_types::{
    Hover, HoverParams, Position, TextDocumentIdentifier, TextDocumentPositionParams, Uri,
};

/// Starts each server's hover request on the editor thread before the merge task runs.
pub(in crate::editor) fn request_hovers(
    servers: Vec<(LanguageServer, Uri)>,
    at: Position,
) -> Vec<impl Future<Output = (usize, Option<Hover>)>> {
    servers
        .into_iter()
        .enumerate()
        .map(|(index, (server, uri))| {
            let params = HoverParams {
                text_document_position_params: TextDocumentPositionParams {
                    text_document: TextDocumentIdentifier { uri },
                    position: at,
                },
                work_done_progress_params: Default::default(),
            };
            let response = server.request::<HoverRequest>(params);
            async move { (index, response.await.ok().flatten()) }
        })
        .collect()
}
