//! Codex's `fileChange` entries read, and the move suffix stripped from a diff.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::model::diff::{FileChangeEntry, FileChangeKind};

/// Parses `item["changes"]` from a Codex `fileChange` item or `item/fileChange/patchUpdated`.
pub fn parse_file_changes(changes: &Value) -> Vec<FileChangeEntry> {
    changes
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let path = entry["path"].as_str()?.trim();
            if path.is_empty() {
                return None;
            }
            let diff = entry["diff"].as_str().unwrap_or_default().to_string();
            let kind_obj = &entry["kind"];
            let kind = match kind_obj["type"].as_str().unwrap_or("update") {
                "add" => FileChangeKind::Add,
                "delete" => FileChangeKind::Delete,
                _ => {
                    let move_path = kind_obj["move_path"]
                        .as_str()
                        .or_else(|| kind_obj["movePath"].as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(PathBuf::from);
                    FileChangeKind::Update { move_path }
                }
            };
            Some(FileChangeEntry {
                path: PathBuf::from(path),
                kind,
                diff,
            })
        })
        .collect()
}

/// Strips the exact structured move suffix (`\n\nMoved to: <destination>`) from a rename diff.
pub fn strip_move_suffix<'a>(diff: &'a str, destination: &Path) -> &'a str {
    let suffix = format!("\n\nMoved to: {}", destination.display());
    if let Some(stripped) = diff.strip_suffix(&suffix) {
        return stripped;
    }
    let crlf_suffix = format!("\r\n\r\nMoved to: {}", destination.display());
    if let Some(stripped) = diff.strip_suffix(&crlf_suffix) {
        return stripped;
    }
    let single = format!("Moved to: {}", destination.display());
    if diff.trim() == single {
        return "";
    }
    diff
}
