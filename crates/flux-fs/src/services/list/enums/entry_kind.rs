/// A file or a directory. A symlink is classified by what it points to; a broken one counts as a
/// file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryKind {
    File,
    Dir,
}
