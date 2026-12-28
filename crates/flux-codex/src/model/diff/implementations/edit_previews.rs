//! A change shown before it's approved: the edit proposal and the structured patch.

use std::fs;

use flux_agent::edits::EditProposal;
use serde_json::{Value, json};

use crate::model::diff::{
    FileChangeEntry, FileChangeKind, Hunk, HunkLine, apply_hunks_forward, parse_hunks,
    strip_move_suffix,
};

/// Builds an [`EditProposal`] preview for a single-file `item/fileChange/requestApproval` card.
pub fn build_edit_proposal(change: &FileChangeEntry) -> EditProposal {
    match &change.kind {
        FileChangeKind::Add => EditProposal {
            path: change.path.clone(),
            original: fs::read_to_string(&change.path).ok(),
            proposed: Ok(change.diff.clone()),
        },
        FileChangeKind::Delete => EditProposal {
            path: change.path.clone(),
            original: fs::read_to_string(&change.path)
                .ok()
                .or_else(|| Some(change.diff.clone())),
            proposed: Ok(String::new()),
        },
        FileChangeKind::Update { move_path } => {
            let target_path = move_path.as_ref().unwrap_or(&change.path).clone();
            let hunk_text = match move_path {
                Some(dest) => strip_move_suffix(&change.diff, dest),
                None => change.diff.as_str(),
            };
            let disk = fs::read_to_string(&change.path).ok();
            let proposed = match disk.as_deref() {
                Some(current) if hunk_text.trim().is_empty() => Ok(current.to_string()),
                Some(current) => apply_hunks_forward(current, hunk_text),
                None => Err(format!("The file doesn't exist: {}", change.path.display())),
            };
            EditProposal {
                path: target_path,
                original: disk,
                proposed,
            }
        }
    }
}

/// One file's change in the shape of Claude's edit results — `{"structuredPatch": [{oldStart,
/// oldLines, newStart, newLines, lines: [" ctx", "-old", "+new"]}]}` — which the chat's edit card
/// draws as a diff. A new file has none: the card shows its text from the call.
pub fn structured_patch(change: &FileChangeEntry) -> Option<Value> {
    let hunks = match &change.kind {
        FileChangeKind::Add => return Some(json!({"type": "create"})),
        // The diff of a deleted file is its whole old text.
        FileChangeKind::Delete => {
            let lines: Vec<HunkLine> = change
                .diff
                .lines()
                .map(|text| HunkLine {
                    tag: '-',
                    text: text.to_string(),
                    no_newline: false,
                })
                .collect();
            if lines.is_empty() {
                return None;
            }
            vec![Hunk {
                old_start: 1,
                old_count: lines.len(),
                new_start: 0,
                new_count: 0,
                lines,
            }]
        }
        FileChangeKind::Update { move_path } => {
            let hunks = match move_path {
                Some(dest) => strip_move_suffix(&change.diff, dest),
                None => change.diff.as_str(),
            };
            parse_hunks(hunks).ok()?
        }
    };
    if hunks.is_empty() {
        return None;
    }
    let hunks: Vec<Value> = hunks
        .iter()
        .map(|hunk| {
            json!({
                "oldStart": hunk.old_start,
                "oldLines": hunk.old_count,
                "newStart": hunk.new_start,
                "newLines": hunk.new_count,
                "lines": hunk
                    .lines
                    .iter()
                    .map(|line| format!("{}{}", line.tag, line.text))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    Some(json!({ "type": "update", "structuredPatch": hunks }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    #[test]
    fn a_change_reads_as_claude_structured_patch() {
        let update = FileChangeEntry {
            path: PathBuf::from("/p/a.txt"),
            kind: FileChangeKind::Update { move_path: None },
            diff: "@@ -2 +2 @@\n-old\n+new\n".into(),
        };
        assert_eq!(
            structured_patch(&update).unwrap()["structuredPatch"],
            json!([{ "oldStart": 2, "oldLines": 1, "newStart": 2, "newLines": 1, "lines": ["-old", "+new"] }])
        );
        let deleted = FileChangeEntry {
            path: PathBuf::from("/p/b.txt"),
            kind: FileChangeKind::Delete,
            diff: "one\ntwo\n".into(),
        };
        assert_eq!(
            structured_patch(&deleted).unwrap()["structuredPatch"][0]["lines"],
            json!(["-one", "-two"])
        );
        let added = FileChangeEntry {
            path: PathBuf::from("/p/c.txt"),
            kind: FileChangeKind::Add,
            diff: "new\n".into(),
        };
        assert_eq!(structured_patch(&added).unwrap()["type"], "create");
    }

    #[test]
    fn approval_preview_forward_applies_patch() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doc.rs");
        fs::write(&path, "fn main() {\n    println!(\"hi\");\n}\n").unwrap();

        let entry = FileChangeEntry {
            path: path.clone(),
            kind: FileChangeKind::Update { move_path: None },
            diff: "@@ -1,3 +1,3 @@\n fn main() {\n-    println!(\"hi\");\n+    println!(\"hello\");\n }\n".into(),
        };
        let prop = build_edit_proposal(&entry);
        assert_eq!(
            prop.original.as_deref(),
            Some("fn main() {\n    println!(\"hi\");\n}\n")
        );
        assert_eq!(
            prop.proposed.as_deref(),
            Ok("fn main() {\n    println!(\"hello\");\n}\n")
        );
    }
}
