#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitResult {
    /// The new commit.
    pub oid: String,
    /// Its message's first line.
    pub summary: String,
}
