//! What the commit window asks the workspace to do.

use std::path::PathBuf;
use std::sync::Arc;

/// What the commit window asks the workspace to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitPanelEvent {
    /// Show the diff of a file.
    OpenDiff(PathBuf),
    /// Open a file (F4, Jump to Source).
    OpenFile(PathBuf),
    /// The panel in a big window, with the diff of the chosen file beside it.
    OpenWindow,
    /// Hide the panel.
    Hide,
    /// Return focus to the editor (Esc).
    FocusEditor,
    /// "Commit and Push…" committed: open the push dialog.
    Push,
    /// Files are gone from disk (deleted, or added ones rolled back with their copies): their
    /// unmodified tabs close.
    Removed(Vec<PathBuf>),
    /// A file of a Claude changelist against its text before Claude (`None` — Claude created it).
    OpenClaudeDiff {
        path: PathBuf,
        repo: usize,
        original: Option<Arc<str>>,
    },
}
