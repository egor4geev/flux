use flux_git::{CommitInfo, Remote};

/// What the dialog reads about a repository in the background.
pub(in crate::git) struct Loaded {
    pub(in crate::git) remotes: Vec<Remote>,
    pub(in crate::git) remote: Option<usize>,
    pub(in crate::git) target: String,
    pub(in crate::git) exists: bool,
    pub(in crate::git) commits: Vec<CommitInfo>,
    pub(in crate::git) error: Option<String>,
}
