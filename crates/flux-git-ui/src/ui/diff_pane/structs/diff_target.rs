use std::path::PathBuf;

use flux_editor::diff_view::DiffSide;

/// What to compare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DiffTarget {
    pub(crate) repo: usize,
    /// Absolute.
    pub(crate) path: PathBuf,
    pub(crate) left: DiffSide,
    pub(crate) right: DiffSide,
}
