use crate::list::DirEntry;

#[derive(Debug, Default)]
pub(in crate::model::tree) struct Dir {
    /// The listing that has been read; `None` means not read yet.
    pub(in crate::model::tree) entries: Option<Vec<DirEntry>>,
    pub(in crate::model::tree) expanded: bool,
}
