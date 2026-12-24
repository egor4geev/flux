/// The groups of the list, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Section {
    /// A folder, its active sessions and the line of its history.
    Folders,
    /// The active sessions in no folder and the line of their history.
    Now,
    /// The sessions of an open history: a folder's or "Now"'s.
    FolderHistory,
}
