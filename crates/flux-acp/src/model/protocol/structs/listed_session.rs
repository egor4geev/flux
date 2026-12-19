use std::path::PathBuf;
use std::time::SystemTime;

/// One session returned by `session/list`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedSession {
    pub session_id: String,
    pub cwd: PathBuf,
    pub title: String,
    pub updated_at: SystemTime,
}
