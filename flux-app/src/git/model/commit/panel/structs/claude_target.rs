use std::path::PathBuf;
use std::sync::Arc;

use gpui::EntityId;

use crate::git::Change;

/// A file of a Claude changelist an operation acts on.
pub(in crate::git) struct ClaudeTarget {
    pub(in crate::git) change: Change,
    pub(in crate::git) session: EntityId,
    /// As Claude wrote it (the session's key).
    pub(in crate::git) path: PathBuf,
    /// The text before Claude; `None` — Claude created the file.
    pub(in crate::git) original: Option<Arc<str>>,
}
