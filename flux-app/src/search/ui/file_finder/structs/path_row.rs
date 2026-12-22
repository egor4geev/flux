/// A list row: the file name and the directory separately, with matched characters in both parts.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::search::ui::file_finder) struct PathRow {
    pub(in crate::search::ui::file_finder) name: String,
    pub(in crate::search::ui::file_finder) name_positions: Vec<usize>,
    /// The directory relative to the root without a trailing `/`; empty means the file is in the
    /// root.
    pub(in crate::search::ui::file_finder) dir: String,
    pub(in crate::search::ui::file_finder) dir_positions: Vec<usize>,
}
