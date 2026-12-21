//! The event of the language servers (`editor::lsp`) that the problems of some files changed.

use std::path::PathBuf;

/// The problems of these files changed: a server published, or one exited (part 8.2: the plugins'
/// `diagnostics-changed`).
#[derive(Debug, Clone, PartialEq)]
pub struct DiagnosticsChanged(pub Vec<PathBuf>);
