use flux_git::Outcome;

/// How a rewrite ended, read right after it (the store's status comes later).
pub(crate) struct Ended {
    pub(crate) outcome: Outcome,
    /// The rebase is still in progress.
    pub(crate) rebasing: bool,
}
