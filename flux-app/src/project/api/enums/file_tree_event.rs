//! Requests and changes from the file tree.

use std::path::PathBuf;

use gpui::SharedString;

/// What the panel asks Workspace to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileTreeEvent {
    /// Opens a file (or activates its tab); `focus` moves focus to the editor, otherwise it stays
    /// in the tree.
    Open { path: PathBuf, focus: bool },
    /// Returns focus to the editor (Esc in the tree).
    FocusEditor,
    /// The file or directory `from` was renamed or moved to `to`: open documents inside it move to
    /// the new paths.
    Moved { from: PathBuf, to: PathBuf },
    /// Files and directories were deleted to the Trash: tabs of documents inside them are closed
    /// (modified ones stay open).
    Removed { paths: Vec<PathBuf> },
    /// An operation failed (or the project can't be watched): an error notification — `title`
    /// says what, `body` why.
    Error {
        title: SharedString,
        body: SharedString,
    },
    /// Files changed on disk (`None`: events were lost, anything may have): open documents follow.
    DiskChanged(Option<Vec<PathBuf>>),
}
