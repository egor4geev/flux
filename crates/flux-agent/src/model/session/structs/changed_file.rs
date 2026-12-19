use std::path::PathBuf;
use std::time::SystemTime;

/// A workspace file modified by the agent in this session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: PathBuf,
    /// Text before the agent's first change in this session; `None` if created by the agent.
    pub original: Option<String>,
    pub changed_at: SystemTime,
}
