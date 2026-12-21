use std::path::PathBuf;
use std::time::SystemTime;

/// A file changed by an agent session, as reported to the commit window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentChangedFile {
    /// The file path as recorded by the session.
    pub path: PathBuf,
    /// When the session last modified the file.
    pub changed_at: SystemTime,
}
