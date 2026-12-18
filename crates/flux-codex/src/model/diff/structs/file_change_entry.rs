use std::path::PathBuf;

use crate::model::diff::FileChangeKind;

/// One parsed entry from `item.changes[]` of a Codex `fileChange` item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChangeEntry {
    pub path: PathBuf,
    pub kind: FileChangeKind,
    pub diff: String,
}
