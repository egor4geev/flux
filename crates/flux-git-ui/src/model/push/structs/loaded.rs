use flux_git::{CommitInfo, Remote};

/// What the dialog reads about a repository in the background.
pub(crate) struct Loaded {
    pub(crate) remotes: Vec<Remote>,
    pub(crate) remote: Option<usize>,
    pub(crate) target: String,
    pub(crate) exists: bool,
    pub(crate) commits: Vec<CommitInfo>,
    pub(crate) error: Option<String>,
}
