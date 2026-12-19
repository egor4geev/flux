use serde_json::Value;

use crate::agents::model::transcript::{LineKind, PatchLine};

/// The lines of `structuredPatch` (`[{oldStart, newStart, lines: [" ctx", "-old", "+new"]}]`),
/// numbered, with a gap between hunks.
pub(in crate::agents) fn patch_lines(structured: &Value) -> Vec<PatchLine> {
    let mut lines = Vec::new();
    for (index, hunk) in structured["structuredPatch"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        if index > 0 {
            lines.push(PatchLine {
                kind: LineKind::Gap,
                old: None,
                new: None,
                text: String::new(),
            });
        }
        let mut old = hunk["oldStart"].as_u64().unwrap_or(1) as usize;
        let mut new = hunk["newStart"].as_u64().unwrap_or(1) as usize;
        for line in hunk["lines"].as_array().into_iter().flatten() {
            let line = line.as_str().unwrap_or("");
            let (kind, text) = match line.chars().next() {
                Some('+') => (LineKind::Added, &line[1..]),
                Some('-') => (LineKind::Removed, &line[1..]),
                Some(' ') => (LineKind::Context, &line[1..]),
                // "\ No newline at end of file" and the like.
                Some('\\') => continue,
                _ => (LineKind::Context, line),
            };
            let (old_number, new_number) = match kind {
                LineKind::Added => {
                    new += 1;
                    (None, Some(new - 1))
                }
                LineKind::Removed => {
                    old += 1;
                    (Some(old - 1), None)
                }
                _ => {
                    old += 1;
                    new += 1;
                    (Some(old - 1), Some(new - 1))
                }
            };
            lines.push(PatchLine {
                kind,
                old: old_number,
                new: new_number,
                text: text.to_string(),
            });
        }
    }
    lines
}

/// How many lines an edit added and removed.
pub(in crate::agents) fn patch_counts(structured: &Value) -> Option<(usize, usize)> {
    let hunks = structured["structuredPatch"].as_array()?;
    let mut added = 0;
    let mut removed = 0;
    for line in hunks
        .iter()
        .flat_map(|hunk| hunk["lines"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
    {
        if line.starts_with('+') {
            added += 1;
        } else if line.starts_with('-') {
            removed += 1;
        }
    }
    Some((added, removed))
}

/// The first line an edit changed (zero-based), to open the file there.
pub(in crate::agents::model::transcript) fn first_changed_line(
    structured: &Value,
) -> Option<usize> {
    patch_lines(structured)
        .into_iter()
        .find(|line| matches!(line.kind, LineKind::Added | LineKind::Removed))
        .and_then(|line| line.new.or(line.old))
        .map(|line| line.saturating_sub(1))
}
