use std::path::PathBuf;
use std::time::SystemTime;

/// A file a Claude session changed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ClaudeFile {
    /// As the session knows it (Claude's path).
    pub path: PathBuf,
    /// Canonical, as git's paths are: the key against the changes.
    pub key: PathBuf,
    pub changed_at: SystemTime,
}
