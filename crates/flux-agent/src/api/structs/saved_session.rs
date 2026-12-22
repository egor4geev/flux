use std::path::PathBuf;
use std::time::SystemTime;

use crate::AgentId;

/// A saved conversation listed in the session history popup or console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedSession {
    pub agent_id: AgentId,
    pub id: String,
    pub title: String,
    /// First user prompt, when available.
    pub prompt: Option<String>,
    /// Git branch where the session started, when known.
    pub branch: Option<String>,
    pub modified: SystemTime,
    /// Approximate size on disk in bytes, if known.
    pub size: Option<u64>,
    /// Local transcript path, when stored as a single file (e.g. Claude `.jsonl`).
    pub path: Option<PathBuf>,
}
