//! A file Flux knows problems of (`editor::diagnostics`), for Flux's tools for Claude and the plugin API.

use flux_lsp::lsp_types;
use gpui::Entity;

use crate::editor::Editor;

/// A file Flux knows problems of: an open document (its servers' and plugins' problems, in its
/// text, unsaved changes included), or one no editor shows, with what its servers published as
/// they sent it.
pub(crate) enum KnownFile {
    Open(Entity<Editor>),
    Published(Vec<lsp_types::Diagnostic>),
}
