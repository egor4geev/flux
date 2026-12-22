use crate::Outcome;

/// What Update Project did in a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateResult {
    pub outcome: Outcome,
    /// The branch and its upstream: "main", "origin/main".
    pub branch: String,
    pub upstream: String,
    /// How many commits came in, and how many files they changed.
    pub commits: u32,
    pub files: u32,
}
