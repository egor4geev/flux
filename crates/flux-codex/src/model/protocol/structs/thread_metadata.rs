use std::path::PathBuf;
use std::time::SystemTime;

/// Parsed metadata from `thread/start`, `thread/resume`, or `thread/read`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThreadMetadata {
    pub thread_id: String,
    pub title: Option<String>,
    pub cwd: Option<PathBuf>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub ephemeral: bool,
    pub path: Option<PathBuf>,
    pub branch: Option<String>,
    pub updated_at: Option<SystemTime>,
}
