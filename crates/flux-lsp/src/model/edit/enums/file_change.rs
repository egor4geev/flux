use std::path::PathBuf;

/// One step of a workspace edit with file operations (code actions: "move to a new file").
#[derive(Debug, Clone, PartialEq)]
pub enum FileChange {
    /// Edits of a file, relative to its text after the previous steps.
    Edit {
        path: PathBuf,
        edits: Vec<lsp_types::TextEdit>,
    },
    Create {
        path: PathBuf,
        overwrite: bool,
        ignore_if_exists: bool,
    },
    Rename {
        from: PathBuf,
        to: PathBuf,
        overwrite: bool,
        ignore_if_exists: bool,
    },
    Delete {
        path: PathBuf,
        recursive: bool,
        ignore_if_not_exists: bool,
    },
}
