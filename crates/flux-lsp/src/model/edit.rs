//! Server edits (`TextEdit`, `WorkspaceEdit`) → our character-range edits.

/// The enums, one per file.
mod enums {
    pub(super) mod file_change;
}
/// Methods by type and free functions by purpose.
mod implementations {
    pub(super) mod document_edits;
    pub(super) mod workspace_edits;
}

pub use enums::file_change::FileChange;
pub use implementations::document_edits::from_lsp;
#[cfg(test)]
use implementations::document_edits::tests::edit;
pub use implementations::workspace_edits::workspace_changes;
pub use implementations::workspace_edits::workspace_files;
