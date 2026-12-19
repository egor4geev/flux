/// What an integration did, for its messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::git::ui::branches::dialogs) enum Integration {
    /// `name` merged into `into` (the current branch).
    Merge { name: String, into: String },
    /// `branch` rebased onto `onto`.
    Rebase { branch: String, onto: String },
    /// "Checkout and Update": `name` checked out and moved forward to `from`.
    Update { name: String, from: String },
}
