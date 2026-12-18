use flux_lsp::ServerStatus;
use flux_lsp::lsp_types::MessageType;

use crate::editor::model::lsp::store::{Progress, Status};

/// What the status bar needs to know about a server.
pub(in crate::editor::model::lsp::store) struct ServerSummary<'a> {
    pub(in crate::editor::model::lsp::store) name: &'a str,
    pub(in crate::editor::model::lsp::store) status: &'a Status,
    /// The oldest work in progress.
    pub(in crate::editor::model::lsp::store) progress: Option<&'a Progress>,
    pub(in crate::editor::model::lsp::store) message: Option<&'a (MessageType, String)>,
    /// A project it couldn't load (health not ok, part 10.5).
    pub(in crate::editor::model::lsp::store) health: Option<&'a ServerStatus>,
}
