use crate::{FileChange, LogCommit};

/// One commit in detail: the commit pane of the Git window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitDetails {
    pub commit: LogCommit,
    /// The whole message (subject and body), trailing blank lines trimmed.
    pub message: String,
    pub committer_email: String,
    /// The files changed against the first parent (a root commit: everything it adds), renames
    /// with their old path.
    pub files: Vec<FileChange>,
}
