use std::path::PathBuf;

/// A resolved ACP CLI executable on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cli {
    pub path: PathBuf,
}
