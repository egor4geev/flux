use std::path::PathBuf;

/// A file that could not be opened.
pub(in crate::workspace) struct OpenError {
    pub(in crate::workspace) path: PathBuf,
    pub(in crate::workspace) reason: String,
}
