use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedThread {
    pub id: String,
    pub cwd: PathBuf,
    pub title: String,
    pub prompt: Option<String>,
    pub branch: Option<String>,
    pub updated_at: SystemTime,
    pub path: Option<PathBuf>,
    pub ephemeral: bool,
}
