use serde::{Deserialize, Serialize};

/// Only the launch constraints survive a restart. Approval and worktree deletion
/// authority must never be reconstructed from console JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SavedSubagent {
    pub(crate) mode: String,
    pub(crate) read_only: bool,
    pub(crate) worktree: Option<String>,
    pub(crate) closed: bool,
}
