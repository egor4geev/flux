/// How a file conflicts: the two letters of an unmerged entry in `git status` (ours, theirs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConflictKind {
    /// `UU`: both sides changed the file.
    BothModified,
    /// `AA`: both sides added a file at this path.
    BothAdded,
    /// `AU`: added on our side only (the other side has no such file and no base).
    AddedByUs,
    /// `UA`: added on their side only.
    AddedByThem,
    /// `DU`: we deleted it, they changed it.
    DeletedByUs,
    /// `UD`: they deleted it, we changed it.
    DeletedByThem,
    /// `DD`: both deleted it (a rename on both sides).
    BothDeleted,
}
