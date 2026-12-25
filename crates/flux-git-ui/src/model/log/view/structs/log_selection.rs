use flux_git::LogCommit;

/// The commits selected in a log, for the commit menu and the operations on them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogSelection {
    pub repo: usize,
    /// Newest first, as the log shows them.
    pub commits: Vec<LogCommit>,
    /// A file's history: the file's path (relative) at the first selected commit.
    pub path: Option<String>,
    /// Whether all of them are in the history of HEAD; `None` — it isn't known (a filtered log).
    pub in_head: Option<bool>,
}
