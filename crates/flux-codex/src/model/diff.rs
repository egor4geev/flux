//! Unified-diff parsing, forward preview, and reverse reconstruction for Codex `fileChange` items.
//!
//! Codex CLI 0.178.0 reports `fileChange` entries in four shapes (`PROTOCOL.md`):
//! - `add`: `diff` is the full new file text.
//! - `delete`: `diff` is the full removed file text.
//! - `update` (`move_path: null`): `diff` is unified hunks without `---`/`+++` file headers.
//! - `update` (`move_path: Some(dest)`): unified hunks followed by `\n\nMoved to: <dest>`.
//!
//! Flux rollback and the Commit changelist need full before/after file text ([`FileDiff`]). We
//! reconstruct `old_text` by reverse-applying hunks against the post-edit file on disk (falling
//! back to forward-applying against a pre-edit snapshot when available), verify every context line,
//! handle mismatches explicitly, and never infer file creation (`old_text: None`) from a missing
//! original.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use flux_agent::FileDiff;
use flux_agent::edits::EditProposal;
use serde_json::{Value, json};

/// Structured operation reported in a Codex `FileUpdateChange`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileChangeKind {
    Add,
    Delete,
    Update { move_path: Option<PathBuf> },
}

/// One parsed entry from `item.changes[]` of a Codex `fileChange` item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChangeEntry {
    pub path: PathBuf,
    pub kind: FileChangeKind,
    pub diff: String,
}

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
        let changes = parse_file_changes(&item["changes"]);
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
    // Pure rename with no textual hunks.
    if hunk_text.trim().is_empty() {
        if let Some(after) = after_snapshot {
            return Some((after.clone(), after));
        }
        if let Some(before) = pre_snapshot {
            return Some((before.to_string(), before.to_string()));
        }
        return None;
    }

    // Primary path: read after-image at destination and reverse-apply hunks (`PROTOCOL.md`).
    if let Some(after) = after_snapshot
        && let Ok(before) = apply_hunks_reverse(&after, hunk_text)
    {
        return Some((before, after));
    }

    // Secondary path: forward-apply against our pre-edit snapshot if the file was later modified.
    if let Some(before) = pre_snapshot
        && let Ok(after) = apply_hunks_forward(before, hunk_text)
    {
        return Some((before.to_string(), after));
    }

    // Explicit mismatch / missing file: never infer creation from a missing original.
    None
}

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
        FileChangeKind::Add => return None,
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

// --- Unified hunk parser & engine ---

#[derive(Debug, Clone)]
struct Hunk {
    old_start: usize,
    old_count: usize,
    new_start: usize,
    new_count: usize,
    lines: Vec<HunkLine>,
}

#[derive(Debug, Clone)]
struct HunkLine {
    tag: char,
    text: String,
    no_newline: bool,
}

/// Applies unified diff hunks in the forward direction (`before -> after`).
pub fn apply_hunks_forward(before: &str, diff: &str) -> Result<String, String> {
    let hunks = parse_hunks(diff)?;
    if hunks.is_empty() {
        return Err("No unified diff hunks found".into());
    }
    apply_parsed_hunks(before, &hunks, false)
}

/// Reverse-applies unified diff hunks (`after -> before`), verifying every context and `+` line.
pub fn apply_hunks_reverse(after: &str, diff: &str) -> Result<String, String> {
    let hunks = parse_hunks(diff)?;
    if hunks.is_empty() {
        return Err("No unified diff hunks found".into());
    }
    apply_parsed_hunks(after, &hunks, true)
}

fn parse_hunks(diff: &str) -> Result<Vec<Hunk>, String> {
    let mut hunks = Vec::new();
    let mut current: Option<Hunk> = None;

    for raw_line in diff.split('\n') {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if line.starts_with("@@ ") {
            if let Some(hunk) = current.take() {
                hunks.push(hunk);
            }
            let (old_start, old_count, new_start, new_count) = parse_hunk_header(line)?;
            current = Some(Hunk {
                old_start,
                old_count,
                new_start,
                new_count,
                lines: Vec::new(),
            });
            continue;
        }
        let Some(hunk) = current.as_mut() else {
            // Skip optional `---`/`+++` or preamble lines before the first hunk header.
            continue;
        };
        if line.starts_with("\\ ") {
            if let Some(last) = hunk.lines.last_mut() {
                last.no_newline = true;
            }
            continue;
        }
        let mut chars = line.chars();
        match chars.next() {
            Some(tag @ (' ' | '-' | '+')) => {
                hunk.lines.push(HunkLine {
                    tag,
                    text: chars.as_str().to_string(),
                    no_newline: false,
                });
            }
            None => {
                // Ignore trailing empty segment caused by splitting a newline-terminated string;
                // mid-hunk blank lines without a leading space are treated as blank context only
                // if the hunk still needs more lines.
                let old_seen = hunk
                    .lines
                    .iter()
                    .filter(|l| l.tag == ' ' || l.tag == '-')
                    .count();
                let new_seen = hunk
                    .lines
                    .iter()
                    .filter(|l| l.tag == ' ' || l.tag == '+')
                    .count();
                if old_seen < hunk.old_count && new_seen < hunk.new_count {
                    hunk.lines.push(HunkLine {
                        tag: ' ',
                        text: String::new(),
                        no_newline: false,
                    });
                }
            }
            Some(_) => {
                // Non-hunk trailing line (e.g. footer after last hunk) closes current hunk.
                if let Some(finished) = current.take() {
                    hunks.push(finished);
                }
            }
        }
    }
    if let Some(hunk) = current.take() {
        hunks.push(hunk);
    }
    Ok(hunks)
}

fn parse_hunk_header(line: &str) -> Result<(usize, usize, usize, usize), String> {
    let rest = line
        .strip_prefix("@@ ")
        .ok_or_else(|| format!("Invalid hunk header: {line}"))?;
    let (ranges, _) = rest
        .split_once(" @@")
        .ok_or_else(|| format!("Unterminated hunk header: {line}"))?;
    let mut parts = ranges.split_whitespace();
    let old_part = parts
        .next()
        .and_then(|s| s.strip_prefix('-'))
        .ok_or_else(|| format!("Missing old range in hunk header: {line}"))?;
    let new_part = parts
        .next()
        .and_then(|s| s.strip_prefix('+'))
        .ok_or_else(|| format!("Missing new range in hunk header: {line}"))?;
    let (old_start, old_count) = parse_range(old_part)?;
    let (new_start, new_count) = parse_range(new_part)?;
    Ok((old_start, old_count, new_start, new_count))
}

fn parse_range(range: &str) -> Result<(usize, usize), String> {
    match range.split_once(',') {
        Some((start, count)) => Ok((
            start
                .parse::<usize>()
                .map_err(|_| format!("Invalid hunk start: {range}"))?,
            count
                .parse::<usize>()
                .map_err(|_| format!("Invalid hunk count: {range}"))?,
        )),
        None => Ok((
            range
                .parse::<usize>()
                .map_err(|_| format!("Invalid hunk start: {range}"))?,
            1,
        )),
    }
}

struct SrcLine<'a> {
    content: &'a str,
    ending: &'a str,
}

fn split_source_lines(text: &str) -> Vec<SrcLine<'_>> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut start = 0;
    for (idx, ch) in text.char_indices() {
        if ch == '\n' {
            let line_end = idx + 1;
            let raw = &text[start..line_end];
            if let Some(content) = raw.strip_suffix("\r\n") {
                out.push(SrcLine {
                    content,
                    ending: "\r\n",
                });
            } else {
                out.push(SrcLine {
                    content: raw.strip_suffix('\n').unwrap_or(raw),
                    ending: "\n",
                });
            }
            start = line_end;
        }
    }
    if start < text.len() {
        out.push(SrcLine {
            content: &text[start..],
            ending: "",
        });
    }
    out
}

fn apply_parsed_hunks(source: &str, hunks: &[Hunk], reverse: bool) -> Result<String, String> {
    let src_lines = split_source_lines(source);
    let default_ending = src_lines
        .iter()
        .find(|line| !line.ending.is_empty())
        .map_or("\n", |line| line.ending);
    let source_ends_without_nl = src_lines.last().is_some_and(|line| line.ending.is_empty());

    let (consume_tag, produce_tag) = if reverse { ('+', '-') } else { ('-', '+') };
    let mut out = String::with_capacity(source.len());
    let mut cursor = 0usize;

    for hunk in hunks {
        let (src_start, src_count) = if reverse {
            (hunk.new_start, hunk.new_count)
        } else {
            (hunk.old_start, hunk.old_count)
        };
        let target_idx = if src_count == 0 {
            src_start
        } else {
            src_start.saturating_sub(1)
        };
        if target_idx < cursor || target_idx > src_lines.len() {
            return Err(format!(
                "Hunk target line {} is out of range for file with {} lines",
                src_start,
                src_lines.len()
            ));
        }
        // Copy untouched lines preceding this hunk.
        for line in &src_lines[cursor..target_idx] {
            out.push_str(line.content);
            out.push_str(line.ending);
        }
        cursor = target_idx;

        let any_explicit_no_nl = hunk.lines.iter().any(|l| l.no_newline);
        let mut last_consumed_had_no_nl = false;

        for (line_idx, hunk_line) in hunk.lines.iter().enumerate() {
            if hunk_line.tag == ' ' {
                let actual = src_lines.get(cursor).ok_or_else(|| {
                    format!("Hunk context past end of file at line {}", cursor + 1)
                })?;
                if actual.content != hunk_line.text {
                    return Err(format!(
                        "Hunk context mismatch at line {}: expected {:?}, found {:?}",
                        cursor + 1,
                        hunk_line.text,
                        actual.content
                    ));
                }
                last_consumed_had_no_nl = actual.ending.is_empty();
                out.push_str(actual.content);
                if !hunk_line.no_newline {
                    out.push_str(actual.ending);
                }
                cursor += 1;
            } else if hunk_line.tag == consume_tag {
                let actual = src_lines
                    .get(cursor)
                    .ok_or_else(|| format!("Hunk line past end of file at line {}", cursor + 1))?;
                if actual.content != hunk_line.text {
                    return Err(format!(
                        "Hunk mismatch at line {}: expected {:?}, found {:?}",
                        cursor + 1,
                        hunk_line.text,
                        actual.content
                    ));
                }
                last_consumed_had_no_nl = actual.ending.is_empty();
                cursor += 1;
            } else if hunk_line.tag == produce_tag {
                out.push_str(&hunk_line.text);
                let is_last_emitted_in_hunk = hunk.lines[line_idx + 1..]
                    .iter()
                    .all(|next| next.tag == consume_tag);
                let preserve_missing_eof_nl = !any_explicit_no_nl
                    && source_ends_without_nl
                    && last_consumed_had_no_nl
                    && is_last_emitted_in_hunk
                    && cursor == src_lines.len();
                if !hunk_line.no_newline && !preserve_missing_eof_nl {
                    out.push_str(default_ending);
                }
            }
        }
    }

    for line in &src_lines[cursor..] {
        out.push_str(line.content);
        out.push_str(line.ending);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
        assert_eq!(structured_patch(&added), None);
    }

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

        let diffs = history_file_diffs([&delete, &rename, &edit].into_iter());
        assert_eq!(diffs["rename"].len(), 2);
        assert_eq!(diffs["edit"][0].old_text.as_deref(), Some("first\n"));
        assert_eq!(diffs["edit"][0].new_text, "second\n");
        assert!(!original.exists());
        assert!(!moved.exists());

        fs::write(&original, "second\n").unwrap();
        let diffs = history_file_diffs([&rename, &edit].into_iter());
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

    #[test]
    fn multi_hunk_and_crlf_and_no_trailing_newline_round_trip() {
        let before = "a\r\nb\r\nc\r\nd\r\ne\r\nf";
        let diff = "@@ -1,3 +1,3 @@\n a\n-b\n+B\n c\n@@ -4,3 +4,3 @@\n d\n e\n-f\n\\ No newline at end of file\n+F\n\\ No newline at end of file\n";
        let after = apply_hunks_forward(before, diff).unwrap();
        assert_eq!(after, "a\r\nB\r\nc\r\nd\r\ne\r\nF");
        let restored = apply_hunks_reverse(&after, diff).unwrap();
        assert_eq!(restored, before);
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
