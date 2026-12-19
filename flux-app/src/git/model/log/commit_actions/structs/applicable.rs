/// What applies to the selected commits right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::git) struct Applicable {
    pub(in crate::git) single: bool,
    /// No merge, rebase, cherry-pick… in progress.
    pub(in crate::git) idle: bool,
    /// HEAD is a branch (rewriting history and reset move it).
    pub(in crate::git) on_branch: bool,
    pub(in crate::git) has_merge: bool,
    /// The (single) commit is HEAD.
    pub(in crate::git) is_head: bool,
    pub(in crate::git) has_parent: bool,
}
