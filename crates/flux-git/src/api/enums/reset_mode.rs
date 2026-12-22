/// How `git reset` treats the index and the working tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResetMode {
    /// Only the branch moves: the changes of the dropped commits stay staged.
    Soft,
    /// The branch and the index: the changes stay in the working tree, unstaged.
    Mixed,
    /// The branch, the index and the working tree: local changes are lost.
    Hard,
    /// As hard, but local changes are kept; refuses if they touch files that differ.
    Keep,
}
