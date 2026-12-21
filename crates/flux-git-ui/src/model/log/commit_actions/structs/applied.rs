use flux_git::Outcome;

/// How a cherry-pick or a revert ended, and whether local changes wait in a stash.
pub(crate) struct Applied {
    pub(crate) outcome: Outcome,
    pub(crate) stashed: bool,
}
