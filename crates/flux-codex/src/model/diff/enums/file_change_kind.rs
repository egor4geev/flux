use std::path::PathBuf;

/// Structured operation reported in a Codex `FileUpdateChange`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileChangeKind {
    Add,
    Delete,
    Update { move_path: Option<PathBuf> },
}
