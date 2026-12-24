/// How a branch is merged into the current one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MergeHow {
    /// A merge commit, unless the branch can simply move forward.
    #[default]
    Auto,
    /// Always with a merge commit (`--no-ff`).
    AlwaysCommit,
    /// Everything the branch has as one ordinary commit (`--squash`).
    Squash,
}
