use std::path::PathBuf;

use gpui::ClipboardItem;

/// What was cut (⌘X) or copied (⌘C), until it is pasted.
#[derive(Debug, Clone)]
pub(in crate::project) struct Clipboard {
    pub(in crate::project) path: PathBuf,
    pub(in crate::project) cut: bool,
    /// What the tree put on the system clipboard for it: while that is still there, ⌘V pastes
    /// `path`, followed through renames and moves.
    pub(in crate::project) item: ClipboardItem,
}
