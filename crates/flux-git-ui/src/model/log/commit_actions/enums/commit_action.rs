use flux_git::RefKind;

/// What the menu of the chosen commits offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CommitAction {
    CopyHash,
    CherryPick,
    CompareWithLocal,
    Checkout,
    /// A branch or a tag that stands on the commit.
    CheckoutRef(String, RefKind),
    NewBranch,
    NewTag,
    Reset,
    Revert,
    Undo,
    Reword,
    Fixup,
    Squash,
    Drop,
    Rebase,
    Parent,
}
