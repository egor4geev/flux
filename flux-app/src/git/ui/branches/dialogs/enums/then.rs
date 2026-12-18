/// What comes after a checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::git::ui::branches::dialogs) enum Then {
    /// A notification of the checkout.
    Report,
    /// "Checkout and Update": the branch moves forward to its remote branch.
    Update(String),
    /// "Checkout and Rebase onto": the branch is rebased onto the given one.
    Rebase(String),
    /// A tag or a commit: HEAD is detached at this commit.
    Detached(String),
}
