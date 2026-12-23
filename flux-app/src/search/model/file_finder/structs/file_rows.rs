/// The rows of the file finder: the recent files (with an empty query) over the files found. The
/// headings are there only when there are recent files.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(in crate::search) struct FileRows {
    pub(in crate::search) recent: usize,
    pub(in crate::search) files: usize,
}
