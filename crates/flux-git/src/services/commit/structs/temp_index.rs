use std::path::PathBuf;

/// An index file in the git directory, removed when dropped.
pub(in crate::services::commit) struct TempIndex {
    pub(in crate::services::commit) path: PathBuf,
}
