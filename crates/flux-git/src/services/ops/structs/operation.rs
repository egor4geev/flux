use crate::status::RepoState;

/// The operation in progress in a repository, for the window: the commit window's banner, the
/// title bar, the merge tool's captions. Read from the files git keeps in its directory.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Operation {
    pub state: RepoState,
    /// Merge, cherry-pick, revert: the commit that comes in (`MERGE_HEAD`, `CHERRY_PICK_HEAD`,
    /// `REVERT_HEAD`).
    pub incoming: Option<String>,
    /// Merge: what is merged as git named it in `MERGE_MSG` ("feature/x", "origin/main").
    pub incoming_name: Option<String>,
    /// Rebase: the branch being rebased ("main"; `None` — a detached HEAD was rebased).
    pub rebase_branch: Option<String>,
    /// Rebase: the commit it is rebased onto.
    pub rebase_onto: Option<String>,
    /// Rebase: the commit being applied when it stopped.
    pub stopped_at: Option<String>,
    /// Rebase: the step being applied (from 1) and how many there are.
    pub step: Option<(u32, u32)>,
    /// The message prepared for the commit that concludes the operation (`MERGE_MSG`), without
    /// comment lines.
    pub message: Option<String>,
}
