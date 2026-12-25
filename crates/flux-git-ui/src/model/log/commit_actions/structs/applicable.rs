/// What applies to the selected commits right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Applicable {
    pub(crate) single: bool,
    /// No merge, rebase, cherry-pick… in progress.
    pub(crate) idle: bool,
    /// HEAD is a branch (rewriting history and reset move it).
    pub(crate) on_branch: bool,
    pub(crate) has_merge: bool,
    /// The (single) commit is HEAD.
    pub(crate) is_head: bool,
    pub(crate) has_parent: bool,
    /// They are all in HEAD's history; `None` — it isn't known.
    pub(crate) in_head: Option<bool>,
}
