/// A row of the file finder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::search) enum FileRow {
    /// Group headings are skipped during navigation.
    RecentHeading,
    BoardsHeading,
    OtherBoardsHeading,
    FilesHeading,
    /// Index into the ranked results, shared by both board groups.
    Board(usize),
    /// A recent file, by its place among them.
    Recent(usize),
    /// A file of the project: the matches of a query, or all of them.
    File(usize),
}
