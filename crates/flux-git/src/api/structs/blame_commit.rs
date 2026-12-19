/// A commit that lines come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlameCommit {
    pub oid: String,
    pub author: String,
    pub author_email: String,
    /// Seconds since the epoch.
    pub author_time: i64,
    pub summary: String,
    /// The file's path in that commit (it may have been renamed since).
    pub path: String,
}
