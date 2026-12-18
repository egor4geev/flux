//! Building the unified text.

use std::ops::Range;

use flux_git::Hunk;

use crate::editor::ui::diff::{Unified, UnifiedLine, line_ranges};

pub(in crate::editor::ui::diff) fn build_unified(
    base: &str,
    text: &str,
    hunks: &[Hunk],
) -> Unified {
    let old_lines = line_ranges(base);
    let new_lines = line_ranges(text);
    let content = |text: &str, range: &Range<usize>| -> String {
        text[range.clone()].trim_end_matches('\n').to_string()
    };
    let mut texts: Vec<String> = Vec::new();
    let mut lines = Vec::new();
    let mut hunk_starts = Vec::new();
    let (mut old, mut new) = (0u32, 0u32);
    let context = |until_new: u32,
                   old: &mut u32,
                   new: &mut u32,
                   texts: &mut Vec<String>,
                   lines: &mut Vec<UnifiedLine>| {
        while *new < until_new {
            if let Some(range) = new_lines.get(*new as usize) {
                texts.push(content(text, range));
                lines.push(UnifiedLine::Context {
                    old: *old,
                    new: *new,
                });
            }
            *old += 1;
            *new += 1;
        }
    };
    for (index, hunk) in hunks.iter().enumerate() {
        context(hunk.new.start, &mut old, &mut new, &mut texts, &mut lines);
        hunk_starts.push(lines.len());
        for line in hunk.old.clone() {
            if let Some(range) = old_lines.get(line as usize) {
                texts.push(content(base, range));
                lines.push(UnifiedLine::Removed {
                    old: line,
                    hunk: index,
                });
            }
        }
        for line in hunk.new.clone() {
            if let Some(range) = new_lines.get(line as usize) {
                texts.push(content(text, range));
                lines.push(UnifiedLine::Added {
                    new: line,
                    hunk: index,
                });
            }
        }
        old = hunk.old.end;
        new = hunk.new.end;
    }
    context(
        new_lines.len() as u32,
        &mut old,
        &mut new,
        &mut texts,
        &mut lines,
    );
    Unified {
        text: texts.join("\n"),
        lines,
        hunk_starts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deleted_file_is_all_removed_lines() {
        let base = "x\ny";
        let hunks = flux_git::diff_lines(base, "");
        let unified = build_unified(base, "", &hunks);
        assert_eq!(unified.text, "x\ny");
        assert_eq!(unified.hunk_starts, vec![0]);
        assert!(
            unified
                .lines
                .iter()
                .all(|line| matches!(line, UnifiedLine::Removed { .. }))
        );
    }
}
