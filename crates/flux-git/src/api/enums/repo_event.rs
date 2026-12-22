use std::path::PathBuf;

/// What changed in a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepoEvent {
    /// Files of the working tree changed (absolute paths).
    WorkTree(Vec<PathBuf>),
    /// HEAD, the index, refs or the operation in progress changed.
    Git,
    /// Events were lost (queue overflow): re-read everything.
    Rescan,
}
