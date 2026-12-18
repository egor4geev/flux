use crate::editor::lsp::ServerKey;
use crate::editor::ui::lsp::status::RowState;

// --- The popup ---

/// A server as the popup shows it ([`LspStore::overview`]).
///
/// [`LspStore::overview`]: crate::editor::model::lsp::store::LspStore::overview
pub(crate) struct ServerRow {
    pub(crate) key: ServerKey,
    /// The first file extension it serves: its icon.
    pub(crate) extension: Option<String>,
    /// Open documents it serves.
    pub(crate) documents: usize,
    pub(crate) state: RowState,
    /// What it printed last as an error (cargo's), for the tooltip of a project problem.
    pub(crate) last_error: Option<String>,
    pub(crate) has_log: bool,
}
