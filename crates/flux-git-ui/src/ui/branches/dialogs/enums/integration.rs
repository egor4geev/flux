/// What an integration did, for its messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::ui::branches::dialogs) enum Integration {
    /// `name` merged into `into` (the current branch); `squash` — as one commit.
    Merge {
        name: String,
        into: String,
        squash: bool,
    },
    /// `branch` rebased onto `onto`.
    Rebase { branch: String, onto: String },
    /// "Checkout and Update": `name` checked out and moved forward to `from`.
    Update { name: String, from: String },
}
