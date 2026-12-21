/// A file's change against HEAD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FileStatus {
    Modified,
    /// New in the index (`git add`), not in HEAD.
    Added,
    Deleted,
    /// Renamed in the index (`git mv`); the old path is [`StatusEntry::orig_path`].
    ///
    /// [`StatusEntry::orig_path`]: crate::StatusEntry::orig_path
    Renamed,
    /// A file became a symlink or the other way round.
    TypeChanged,
    /// Not tracked: "Unversioned Files".
    Untracked,
    /// Unmerged: a merge, rebase, cherry-pick or unstash stopped on a conflict.
    Conflicted,
}
