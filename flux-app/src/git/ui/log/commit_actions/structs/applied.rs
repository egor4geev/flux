use flux_git::Outcome;

/// How a cherry-pick or a revert ended, and whether local changes wait in a stash.
pub(in crate::git::ui::log::commit_actions) struct Applied {
    pub(in crate::git::ui::log::commit_actions) outcome: Outcome,
    pub(in crate::git::ui::log::commit_actions) stashed: bool,
}
