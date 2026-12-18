use std::path::PathBuf;
use std::sync::Arc;

use gpui::EntityId;

use crate::git::Change;

/// A file of a Claude changelist an operation acts on.
pub(in crate::git::ui::commit::panel) struct ClaudeTarget {
    pub(in crate::git::ui::commit::panel) change: Change,
    pub(in crate::git::ui::commit::panel) session: EntityId,
    /// As Claude wrote it (the session's key).
    pub(in crate::git::ui::commit::panel) path: PathBuf,
    /// The text before Claude; `None` — Claude created the file.
    pub(in crate::git::ui::commit::panel) original: Option<Arc<str>>,
}
