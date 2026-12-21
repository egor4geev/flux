use flux_lsp::ServerStatus;
use flux_lsp::lsp_types::MessageType;

use crate::model::lsp::store::{Progress, Status};

/// What the status bar needs to know about a server.
pub(in crate::model::lsp::store) struct ServerSummary<'a> {
    pub(in crate::model::lsp::store) name: &'a str,
    pub(in crate::model::lsp::store) status: &'a Status,
    /// The oldest work in progress.
    pub(in crate::model::lsp::store) progress: Option<&'a Progress>,
    pub(in crate::model::lsp::store) message: Option<&'a (MessageType, String)>,
    /// A project it couldn't load (health not ok, part 10.5).
    pub(in crate::model::lsp::store) health: Option<&'a ServerStatus>,
}
