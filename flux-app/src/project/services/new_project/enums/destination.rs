/// What stands where the project's folder will be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Destination {
    /// Nothing: the folder will be made.
    Free,
    /// An empty folder: the files go into it.
    Empty,
    /// A folder with something in it.
    Occupied,
    /// A file or a link.
    NotAFolder,
    /// The folder the project goes into is gone, or isn't a folder.
    NoParent,
    /// It can't be read or written.
    Denied,
}
