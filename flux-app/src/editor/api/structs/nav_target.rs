//! A place a language server named (`editor::locations`): a file and an LSP range in it.

use std::path::PathBuf;

use flux_lsp::lsp_types;

/// A place the server named: a file and an LSP range in it (converted to characters only against
/// the text it is opened with).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NavTarget {
    pub path: PathBuf,
    pub range: lsp_types::Range,
}
