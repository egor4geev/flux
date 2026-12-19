use flux_git::Outcome;

/// How a cherry-pick or a revert ended, and whether local changes wait in a stash.
pub(in crate::git) struct Applied {
    pub(in crate::git) outcome: Outcome,
    pub(in crate::git) stashed: bool,
}
