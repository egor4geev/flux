//! The files' diffs rebuilt from the pre-change snapshot or the disk, for the live turn and
//! for the history.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use flux_agent::FileDiff;
use serde_json::Value;

use crate::model::diff::{
    FileChangeEntry, FileChangeKind, apply_hunks_forward, apply_hunks_reverse, project_changes,
    strip_move_suffix,
};

/// Snapshots existing files referenced by `changes` before Codex applies them.
pub fn snapshot_before(changes: &[FileChangeEntry]) -> HashMap<PathBuf, String> {
    let mut snapshots = HashMap::new();
    for change in changes {
        if matches!(change.kind, FileChangeKind::Update { .. })
            && !snapshots.contains_key(&change.path)
            && let Ok(text) = fs::read_to_string(&change.path)
        {
            snapshots.insert(change.path.clone(), text);
        }
    }
    snapshots
}

/// Reconstructs full-file [`FileDiff`] records for a **completed** `fileChange` item.
///
/// Never call this for `declined`, `failed`, or `interrupted` items: Codex leaves proposed patches
/// on declined items (`PROTOCOL.md`).
pub fn reconstruct_file_diffs(
    changes: &[FileChangeEntry],
    pre_snapshots: &HashMap<PathBuf, String>,
) -> Vec<FileDiff> {
    reconstruct_file_diffs_with(changes, pre_snapshots, |path| fs::read_to_string(path).ok())
}

fn reconstruct_file_diffs_with(
    changes: &[FileChangeEntry],
    pre_snapshots: &HashMap<PathBuf, String>,
    mut after_text: impl FnMut(&Path) -> Option<String>,
) -> Vec<FileDiff> {
    let mut diffs = Vec::new();
    for change in changes {
        match &change.kind {
            FileChangeKind::Add => {
                diffs.push(FileDiff {
                    path: change.path.clone(),
                    old_text: None,
                    new_text: change.diff.clone(),
                });
            }
            FileChangeKind::Delete => {
                diffs.push(FileDiff {
                    path: change.path.clone(),
                    old_text: Some(change.diff.clone()),
                    new_text: String::new(),
                });
            }
            FileChangeKind::Update { move_path: None } => {
                if let Some((old_text, new_text)) = reconstruct_update(
                    &change.diff,
                    pre_snapshots.get(&change.path).map(String::as_str),
                    after_text(&change.path),
                ) {
                    diffs.push(FileDiff {
                        path: change.path.clone(),
                        old_text: Some(old_text),
                        new_text,
                    });
                }
            }
            FileChangeKind::Update {
                move_path: Some(dest),
            } => {
                let hunk_text = strip_move_suffix(&change.diff, dest);
                if let Some((old_text, new_text)) = reconstruct_update(
                    hunk_text,
                    pre_snapshots.get(&change.path).map(String::as_str),
                    after_text(dest),
                ) {
                    // Emit both halves so Flux rollback restores the old path and trashes the new
                    // destination path byte-for-byte.
                    diffs.push(FileDiff {
                        path: change.path.clone(),
                        old_text: Some(old_text),
                        new_text: String::new(),
                    });
                    diffs.push(FileDiff {
                        path: dest.clone(),
                        old_text: None,
                        new_text,
                    });
                }
            }
        }
    }
    diffs
}

/// Reconstruct older patches against the text just after each edit. A path already visited may
/// be absent or have an unknown state, so only the newest edit can read its after-text from disk.
pub(crate) fn history_file_diffs<'a>(
    root: &Path,
    newest_first: impl Iterator<Item = &'a Value>,
) -> HashMap<String, Vec<FileDiff>> {
    let mut snapshots = HashMap::new();
    let mut by_item = HashMap::new();
    let no_pre_snapshots = HashMap::new();
    for item in newest_first {
        if item["type"] != "fileChange" || item["status"] != "completed" {
            continue;
        }
        let Some(id) = item["id"].as_str().filter(|id| !id.is_empty()) else {
            continue;
        };
        if by_item.contains_key(id) {
            continue;
        }
        let changes = project_changes(&item["changes"], Some(root));
        let diffs = reconstruct_file_diffs_with(&changes, &no_pre_snapshots, |path| {
            snapshots
                .get(path)
                .cloned()
                .unwrap_or_else(|| fs::read_to_string(path).ok())
        });
        for change in changes {
            snapshots.insert(change.path, None);
            if let FileChangeKind::Update {
                move_path: Some(dest),
            } = change.kind
            {
                snapshots.insert(dest, None);
            }
        }
        for diff in &diffs {
            snapshots.insert(diff.path.clone(), diff.old_text.clone());
        }
        by_item.insert(id.to_string(), diffs);
    }
    by_item
}

fn reconstruct_update(
    hunk_text: &str,
    pre_snapshot: Option<&str>,
    after_snapshot: Option<String>,
) -> Option<(String, String)> {
    // Prefer a verified pre-edit image. If the file changed again while the event was
    // in flight, the card must keep the original expected text, not absorb later changes.
    if let Some(before) = pre_snapshot {
        if hunk_text.trim().is_empty() {
            return Some((before.to_string(), before.to_string()));
        }
        if let Ok(after) = apply_hunks_forward(before, hunk_text) {
            return Some((before.to_string(), after));
        }
    }

    // A rename without hunks and without a pre-image cannot prove the identity of
    // whatever is at the destination now. Never offer to remove it on that basis.
    if let Some(after) = after_snapshot
        && let Ok(before) = apply_hunks_reverse(&after, hunk_text)
        && apply_hunks_forward(&before, hunk_text).is_ok_and(|text| text == after)
    {
        return Some((before, after));
    }

    // Explicit mismatch / missing file: never infer creation from a missing original.
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::parse_file_changes;
    use serde_json::json;

    #[test]
    fn reverses_all_four_captured_codex_change_types_byte_for_byte() {
        let dir = tempfile::tempdir().unwrap();
        let add_path = dir.path().join("add.txt");
        let edit_path = dir.path().join("edit.txt");
        let old_path = dir.path().join("old.txt");
        let new_path = dir.path().join("new.txt");
        let remove_path = dir.path().join("remove.txt");

        // Post-edit disk state after Codex applied all four changes.
        fs::write(&add_path, "added\n").unwrap();
        fs::write(&edit_path, "alpha\nworld 🌍\nomega\n").unwrap();
        fs::write(&new_path, "moved\n").unwrap();

        let payload = json!([
            {"path": add_path, "kind": {"type": "add"}, "diff": "added\n"},
            {
                "path": edit_path,
                "kind": {"type": "update", "move_path": null},
                "diff": "@@ -1,3 +1,3 @@\n alpha\n-мир 🌊\n+world 🌍\n omega\n"
            },
            {
                "path": old_path,
                "kind": {"type": "update", "move_path": new_path},
                "diff": format!("@@ -1 +1 @@\n-move me\n+moved\n\n\nMoved to: {}", new_path.display())
            },
            {"path": remove_path, "kind": {"type": "delete"}, "diff": "gone\n"}
        ]);

        let entries = parse_file_changes(&payload);
        assert_eq!(entries.len(), 4);
        let diffs = reconstruct_file_diffs(&entries, &HashMap::new());
        assert_eq!(diffs.len(), 5);

        // 1. Add
        assert_eq!(diffs[0].path, add_path);
        assert_eq!(diffs[0].old_text, None);
        assert_eq!(diffs[0].new_text, "added\n");

        // 2. Update with Cyrillic + emoji restored byte-for-byte
        assert_eq!(diffs[1].path, edit_path);
        assert_eq!(diffs[1].old_text.as_deref(), Some("alpha\nмир 🌊\nomega\n"));
        assert_eq!(diffs[1].new_text, "alpha\nworld 🌍\nomega\n");

        // 3. Rename emits both old (restored) and new (created -> trash on rollback)
        assert_eq!(diffs[2].path, old_path);
        assert_eq!(diffs[2].old_text.as_deref(), Some("move me\n"));
        assert_eq!(diffs[2].new_text, "");
        assert_eq!(diffs[3].path, new_path);
        assert_eq!(diffs[3].old_text, None);
        assert_eq!(diffs[3].new_text, "moved\n");

        // 4. Delete
        assert_eq!(diffs[4].path, remove_path);
        assert_eq!(diffs[4].old_text.as_deref(), Some("gone\n"));
        assert_eq!(diffs[4].new_text, "");
    }

    #[test]
    fn history_rewinds_later_edits_before_reconstructing_older_ones() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("original.txt");
        let moved = dir.path().join("moved.txt");
        let change = |id: &str, path: &Path, kind: Value, diff: &str| {
            json!({
                "type": "fileChange", "id": id, "status": "completed",
                "changes": [{ "path": path, "kind": kind, "diff": diff }]
            })
        };
        let edit = change(
            "edit",
            &original,
            json!({ "type": "update" }),
            "@@ -1 +1 @@\n-first\n+second\n",
        );
        let rename = change(
            "rename",
            &original,
            json!({ "type": "update", "move_path": moved }),
            &format!(
                "@@ -1 +1 @@\n-second\n+third\n\n\nMoved to: {}",
                moved.display()
            ),
        );
        let delete = change("delete", &moved, json!({ "type": "delete" }), "third\n");

        let diffs = history_file_diffs(dir.path(), [&delete, &rename, &edit].into_iter());
        assert_eq!(diffs["rename"].len(), 2);
        assert_eq!(diffs["edit"][0].old_text.as_deref(), Some("first\n"));
        assert_eq!(diffs["edit"][0].new_text, "second\n");
        assert!(!original.exists());
        assert!(!moved.exists());

        fs::write(&original, "second\n").unwrap();
        let diffs = history_file_diffs(dir.path(), [&rename, &edit].into_iter());
        assert!(diffs["rename"].is_empty());
        assert!(diffs["edit"].is_empty());
    }

    #[test]
    fn mismatch_or_missing_file_never_infers_creation() {
        let dir = tempfile::tempdir().unwrap();
        let edit_path = dir.path().join("changed.txt");
        fs::write(&edit_path, "completely different content\n").unwrap();

        let entries = parse_file_changes(&json!([
            {
                "path": edit_path,
                "kind": {"type": "update", "move_path": null},
                "diff": "@@ -1,3 +1,3 @@\n alpha\n-old\n+new\n omega\n"
            },
            {
                "path": dir.path().join("missing.txt"),
                "kind": {"type": "update", "move_path": null},
                "diff": "@@ -1 +1 @@\n-a\n+b\n"
            }
        ]));

        let diffs = reconstruct_file_diffs(&entries, &HashMap::new());
        assert!(diffs.is_empty());
    }

    #[test]
    fn falls_back_to_pre_snapshot_when_disk_changed_later() {
        let dir = tempfile::tempdir().unwrap();
        let edit_path = dir.path().join("later.txt");
        fs::write(&edit_path, "user edited this afterwards\n").unwrap();

        let mut snapshots = HashMap::new();
        snapshots.insert(edit_path.clone(), "line1\nold\nline3\n".to_string());

        let entries = parse_file_changes(&json!([{
            "path": edit_path,
            "kind": {"type": "update", "move_path": null},
            "diff": "@@ -1,3 +1,3 @@\n line1\n-old\n+new\n line3\n"
        }]));

        let diffs = reconstruct_file_diffs(&entries, &snapshots);
        assert_eq!(diffs.len(), 1);
        assert_eq!(diffs[0].old_text.as_deref(), Some("line1\nold\nline3\n"));
        assert_eq!(diffs[0].new_text, "line1\nnew\nline3\n");
    }
}
