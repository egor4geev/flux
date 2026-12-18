/// The current branch and its upstream.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BranchState {
    /// The commit HEAD points to; `None` before the first commit.
    pub oid: Option<String>,
    /// The checked-out branch; `None` — detached HEAD.
    pub head: Option<String>,
    /// `origin/main`.
    pub upstream: Option<String>,
    /// Commits ahead of and behind the upstream.
    pub ahead: u32,
    pub behind: u32,
}
