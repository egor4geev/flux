/// What applies to the selected commits right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::git::ui::log::commit_actions) struct Applicable {
    pub(in crate::git::ui::log::commit_actions) single: bool,
    /// No merge, rebase, cherry-pick… in progress.
    pub(in crate::git::ui::log::commit_actions) idle: bool,
    /// HEAD is a branch (rewriting history and reset move it).
    pub(in crate::git::ui::log::commit_actions) on_branch: bool,
    pub(in crate::git::ui::log::commit_actions) has_merge: bool,
    /// The (single) commit is HEAD.
    pub(in crate::git::ui::log::commit_actions) is_head: bool,
    pub(in crate::git::ui::log::commit_actions) has_parent: bool,
}
