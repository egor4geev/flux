use std::sync::Arc;

/// A file found by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::search::ui::project_search) struct FileHit {
    /// Relative to the root, with `/`.
    pub(in crate::search::ui::project_search) path: Arc<str>,
    /// Matched characters: `char` indices into `path`.
    pub(in crate::search::ui::project_search) positions: Vec<usize>,
}
