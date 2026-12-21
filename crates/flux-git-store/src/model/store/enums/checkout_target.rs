/// What to check out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckoutTarget {
    /// A local branch.
    Local(String),
    /// A remote branch ("origin/feature/x") as a new local branch `local` tracking it.
    Remote {
        remote_branch: String,
        local: String,
    },
    /// A tag or a commit: HEAD is detached.
    Revision(String),
}
