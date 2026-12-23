/// A row of the file finder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::search) enum FileRow {
    /// The heading of the recent files, and of the other ones.
    RecentHeading,
    FilesHeading,
    /// A recent file, by its place among them.
    Recent(usize),
    /// A file of the project: the matches of a query, or all of them.
    File(usize),
}
