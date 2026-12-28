//! Unified diff hunks parsed and applied forward or in reverse.

use crate::model::diff::{Hunk, HunkLine, SrcLine};

// --- Unified hunk parser & engine ---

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

pub(in crate::model::diff) fn parse_hunks(diff: &str) -> Result<Vec<Hunk>, String> {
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
    for hunk in &hunks {
        let old = hunk.lines.iter().filter(|l| l.tag != '+').count();
        let new = hunk.lines.iter().filter(|l| l.tag != '-').count();
        if old != hunk.old_count
            || new != hunk.new_count
            || hunk.old_start.checked_add(old).is_none()
            || hunk.new_start.checked_add(new).is_none()
        {
            return Err("Invalid unified diff range".into());
        }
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

    #[test]
    fn multi_hunk_and_crlf_and_no_trailing_newline_round_trip() {
        let before = "a\r\nb\r\nc\r\nd\r\ne\r\nf";
        let diff = "@@ -1,3 +1,3 @@\n a\n-b\n+B\n c\n@@ -4,3 +4,3 @@\n d\n e\n-f\n\\ No newline at end of file\n+F\n\\ No newline at end of file\n";
        let after = apply_hunks_forward(before, diff).unwrap();
        assert_eq!(after, "a\r\nB\r\nc\r\nd\r\ne\r\nF");
        let restored = apply_hunks_reverse(&after, diff).unwrap();
        assert_eq!(restored, before);
    }
}
