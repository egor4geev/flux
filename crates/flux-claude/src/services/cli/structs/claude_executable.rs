use std::path::PathBuf;

/// A `claude` executable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cli {
    pub path: PathBuf,
}
