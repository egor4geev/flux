/// A commit in the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogCommit {
    pub oid: String,
    /// Parents in order: the first one is the branch the commit was made on; a merge has two or
    /// more; a root commit has none.
    pub parents: Vec<String>,
    pub summary: String,
    pub author: String,
    pub author_email: String,
    /// Seconds since the epoch.
    pub author_time: i64,
    pub committer: String,
    pub commit_time: i64,
}
