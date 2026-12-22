use std::sync::Arc;

/// A file found by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::search) struct FileHit {
    /// Relative to the root, with `/`.
    pub(in crate::search) path: Arc<str>,
    /// Matched characters: `char` indices into `path`.
    pub(in crate::search) positions: Vec<usize>,
}
