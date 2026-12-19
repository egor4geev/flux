use crate::CommitFile;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitRequest {
    pub message: String,
    /// Replace the last commit (its changes stay, the checked files are added to them).
    pub amend: bool,
    pub files: Vec<CommitFile>,
    /// "Name <email>" instead of the configured author.
    pub author: Option<String>,
}
