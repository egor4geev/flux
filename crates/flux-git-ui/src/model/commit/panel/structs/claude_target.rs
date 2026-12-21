use std::path::PathBuf;
use std::sync::Arc;

use gpui::EntityId;

use crate::Change;

/// A file of a Claude changelist an operation acts on.
pub(crate) struct ClaudeTarget {
    pub(crate) change: Change,
    pub(crate) session: EntityId,
    /// As Claude wrote it (the session's key).
    pub(crate) path: PathBuf,
    /// The text before Claude; `None` — Claude created the file.
    pub(crate) original: Option<Arc<str>>,
}
