use std::path::PathBuf;

/// A place in a file: Back and Forward return to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    pub path: PathBuf,
    /// Character index; clamped to the document when going there.
    pub position: usize,
}
