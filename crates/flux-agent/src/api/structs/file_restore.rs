use std::path::PathBuf;

/// Before/after snapshots of a file for rolling back a turn, one edit, or to a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRestore {
    pub path: PathBuf,
    /// Text before the first edit; `None` if the edit created the file.
    pub before: Option<String>,
    /// Expected text after the last edit, when known.
    pub after: Option<String>,
}
