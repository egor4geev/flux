//! Codex's `fileChange` entries read, and the move suffix stripped from a diff.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::model::diff::{FileChangeEntry, FileChangeKind};

/// Parses `item["changes"]` from a Codex `fileChange` item or `item/fileChange/patchUpdated`.
pub fn parse_file_changes(changes: &Value) -> Vec<FileChangeEntry> {
    changes
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let path = entry["path"].as_str()?;
            if path.trim().is_empty() {
                return None;
            }
            let diff = entry["diff"].as_str()?.to_string();
            let kind_obj = &entry["kind"];
            let kind = match kind_obj["type"].as_str().or_else(|| kind_obj.as_str())? {
                "add" => FileChangeKind::Add,
                "delete" => FileChangeKind::Delete,
                "update" => {
                    let move_path = kind_obj["move_path"]
                        .as_str()
                        .or_else(|| kind_obj["movePath"].as_str())
                        .filter(|s| !s.is_empty())
                        .map(PathBuf::from);
                    FileChangeKind::Update { move_path }
                }
                _ => return None,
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

/// Keep the same paths for preview, replay, the live event and the eventual rollback.
/// Reject a partial list: a preview must never appear to approve fewer files than requested.
pub(crate) fn project_changes(changes: &Value, root: Option<&Path>) -> Vec<FileChangeEntry> {
    let Some(root) = root else { return Vec::new() };
    let mut entries = parse_file_changes(changes);
    if changes
        .as_array()
        .is_none_or(|array| array.len() != entries.len())
    {
        return Vec::new();
    }
    for entry in &mut entries {
        let Some(path) = flux_agent::project_file(root, &entry.path) else {
            return Vec::new();
        };
        entry.path = path;
        if let FileChangeKind::Update {
            move_path: Some(dest),
        } = &mut entry.kind
        {
            let Some(target) = flux_agent::project_file(root, dest) else {
                return Vec::new();
            };
            if target == entry.path {
                return Vec::new();
            }
            entry.diff = strip_move_suffix(&entry.diff, dest).to_owned();
            *dest = target;
        }
    }
    entries
}

/// Old recorded apply_patch results carry a path-keyed map. Only a structured end event
/// confirms application. A function call's input and its free-form output are not evidence.
pub(crate) fn history_item(mut row: Value) -> Value {
    let mut item = row
        .as_object_mut()
        .and_then(|object| object.remove("item"))
        .unwrap_or_else(|| row.take());
    if item["type"] == "patch_apply_end" {
        let changes: Vec<_> = item["changes"].as_object().into_iter().flatten().map(|(path, change)| {
            let diff = if change["type"] == "update" { &change["unified_diff"] } else { &change["content"] };
            json!({"path": path, "kind": {"type": change["type"], "move_path": change["move_path"]}, "diff": diff})
        }).collect();
        item = json!({
            "type": "fileChange", "id": item["call_id"],
            "status": if item["success"] == true { "completed" } else { "failed" },
            "changes": changes
        });
    }
    if item.is_object() && item["threadId"].is_null() && row["threadId"].is_string() {
        item["threadId"] = row["threadId"].take();
    }
    item
}
