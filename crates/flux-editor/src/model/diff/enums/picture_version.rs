use std::path::PathBuf;

/// Where a version of a picture is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PictureVersion {
    /// `rev:path` of repository `repo`.
    Revision {
        repo: usize,
        rev: String,
        path: String,
    },
    /// The file in the working tree.
    File(PathBuf),
    /// There is none: the file is new, or deleted.
    Missing,
}
