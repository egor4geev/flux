use std::path::PathBuf;

/// A resolved Codex CLI executable on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexCli {
    pub path: PathBuf,
}
