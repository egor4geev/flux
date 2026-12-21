/// The groups of the list, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Section {
    Folders,
    Now,
    FolderHistory,
    Recent,
    Week,
    All,
}
