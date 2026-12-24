use flux_editor::diff_view::DiffSide;
use flux_git::FileChange;

/// A file of the list and what its diff compares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ListedFile {
    pub(crate) change: FileChange,
    pub(crate) left: DiffSide,
    pub(crate) right: DiffSide,
}
