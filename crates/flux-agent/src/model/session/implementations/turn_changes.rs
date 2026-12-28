//! The files a turn changed, with added and removed line counts, and what restores them.

use std::path::Path;

use serde_json::Value;

use crate::model::session::{
    Entry, EntryKind, FileDiff, FileRestore, ToolCall, ToolEntry, ToolState, TurnFile,
};

pub(in crate::model::session) fn collect_turn_changes(
    entries: &[Entry],
    files: &mut Vec<TurnFile>,
) {
    for entry in entries {
        let EntryKind::Tool(tool) = &entry.kind else {
            continue;
        };
        collect_turn_changes(&tool.children, files);
        if tool.state != ToolState::Done && !command_with_changes(tool) {
            continue;
        }
        let result = tool.result.as_ref();
        let structured = result.and_then(|r| r.structured.as_ref());
        let diffs = result.map(|r| r.diffs.as_slice()).unwrap_or(&[]);

        if diffs.len() > 1 {
            for diff in diffs {
                let created = diff.old_text.is_none();
                let (added, removed) = diff_line_counts(diff.old_text.as_deref(), &diff.new_text);
                record_turn_file(files, &diff.path, added, removed, created);
            }
        } else if let Some(path) = tool
            .call
            .edited_path()
            .filter(|path| !path.as_os_str().is_empty())
        {
            let matching_diff = diffs
                .iter()
                .find(|d| d.path == *path)
                .or_else(|| diffs.first());
            let created = (matches!(tool.call, ToolCall::Write { .. })
                && structured.is_some_and(|r| r["type"] == "create"))
                || matching_diff.is_some_and(|d| d.old_text.is_none());
            let (mut added, removed) = if let Some(s) = structured.filter(|s| {
                s["structuredPatch"]
                    .as_array()
                    .is_some_and(|a| !a.is_empty())
            }) {
                patch_line_counts(s)
            } else if let Some(diff) = matching_diff {
                diff_line_counts(diff.old_text.as_deref(), &diff.new_text)
            } else {
                structured.map_or((0, 0), patch_line_counts)
            };
            if let (true, 0, ToolCall::Write { content, .. }) = (created, added, &tool.call) {
                added = content.lines().count();
            }
            record_turn_file(files, path, added, removed, created);
        } else if !diffs.is_empty() {
            for diff in diffs {
                let created = diff.old_text.is_none();
                let (added, removed) = diff_line_counts(diff.old_text.as_deref(), &diff.new_text);
                record_turn_file(files, &diff.path, added, removed, created);
            }
        }
    }
}

fn record_turn_file(
    files: &mut Vec<TurnFile>,
    path: &Path,
    added: usize,
    removed: usize,
    created: bool,
) {
    match files.iter_mut().find(|file| file.path == path) {
        Some(file) => {
            file.added += added;
            file.removed += removed;
        }
        None => files.push(TurnFile {
            path: path.to_path_buf(),
            added,
            removed,
            created,
        }),
    }
}

pub(in crate::model::session) fn collect_restores(entries: &[Entry], files: &mut Vec<FileRestore>) {
    for entry in entries {
        let EntryKind::Tool(tool) = &entry.kind else {
            continue;
        };
        collect_restores(&tool.children, files);
        for restore in restores_of(tool) {
            match files.iter_mut().find(|file| file.path == restore.path) {
                // A gap between snapshots means someone else wrote the file in between.
                // Keep only the latest uninterrupted sequence, never undo across that gap.
                Some(file) if file.after.is_some() && file.after != restore.before => {
                    *file = restore
                }
                Some(file) => file.after = restore.after,
                None => files.push(restore),
            }
        }
    }
}

/// A command that changed files (a Codex command approved outside the sandbox reports them as
/// diffs): they count whether or not it succeeded — a failing script may have written them.
fn command_with_changes(tool: &ToolEntry) -> bool {
    matches!(tool.call, ToolCall::Command { .. })
        && tool
            .result
            .as_ref()
            .is_some_and(|result| !result.diffs.is_empty())
}

fn restores_of(tool: &ToolEntry) -> Vec<FileRestore> {
    if tool.state != ToolState::Done && !command_with_changes(tool) {
        return Vec::new();
    }
    let Some(result) = tool.result.as_ref() else {
        return Vec::new();
    };
    if !result.diffs.is_empty() {
        return result
            .diffs
            .iter()
            .map(|diff| diff_restore(tool, diff))
            .collect();
    }
    restore_of(tool).into_iter().collect()
}

fn diff_restore(tool: &ToolEntry, diff: &FileDiff) -> FileRestore {
    // Deleting a file differs from leaving an empty file. In particular a subsequent
    // empty file at a deleted path must not be overwritten when restoring it.
    let deleted = tool.input["delete"] == true && diff.new_text.is_empty();
    FileRestore {
        path: diff.path.clone(),
        before: diff.old_text.clone(),
        after: (!deleted).then(|| diff.new_text.clone()),
    }
}

pub(in crate::model::session) fn restore_of(tool: &ToolEntry) -> Option<FileRestore> {
    if tool.state != ToolState::Done {
        return None;
    }
    let result = tool.result.as_ref()?;
    if let Some(diff) = result.diffs.first() {
        return Some(diff_restore(tool, diff));
    }
    let path = tool
        .call
        .edited_path()
        .filter(|path| !path.as_os_str().is_empty())?;
    let structured = result.structured.as_ref()?;
    let created = matches!(tool.call, ToolCall::Write { .. }) && structured["type"] == "create";
    let before = if created {
        None
    } else {
        Some(structured["originalFile"].as_str()?.to_string())
    };
    let after = crate::edits::proposed_text(&tool.name, &tool.input, before.as_deref()).ok();
    Some(FileRestore {
        path: path.clone(),
        before,
        after,
    })
}

fn patch_line_counts(structured: &Value) -> (usize, usize) {
    let mut counts = (0, 0);
    for line in structured["structuredPatch"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|hunk| hunk["lines"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
    {
        if line.starts_with('+') {
            counts.0 += 1;
        } else if line.starts_with('-') {
            counts.1 += 1;
        }
    }
    counts
}

fn diff_line_counts(old: Option<&str>, new: &str) -> (usize, usize) {
    let Some(old) = old else {
        return (new.lines().count(), 0);
    };
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    // Trim common prefix and suffix for an accurate, O(n) estimate of changed lines.
    let prefix = old_lines
        .iter()
        .zip(&new_lines)
        .take_while(|(a, b)| a == b)
        .count();
    let old_rem = &old_lines[prefix..];
    let new_rem = &new_lines[prefix..];
    let suffix = old_rem
        .iter()
        .rev()
        .zip(new_rem.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let removed = old_rem.len() - suffix;
    let added = new_rem.len() - suffix;
    (added, removed)
}
