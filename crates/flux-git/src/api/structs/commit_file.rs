use crate::CommitContent;

/// A file to commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitFile {
    /// Relative to the working tree, with `/`.
    pub path: String,
    pub content: CommitContent,
}
