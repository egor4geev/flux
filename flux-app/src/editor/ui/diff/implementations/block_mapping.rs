//! The model: the compared texts, their blocks, the lines mapped between the sides.

use std::ops::Range;
use std::sync::Arc;

use flux_git::{Hunk, HunkKind};

use crate::base::theme;
use crate::editor::ui::diff::{BlockWords, DiffModel};

/// Changed words are looked for only in blocks up to this many lines a side (a rewritten file
/// would cost a long diff every time it changes).
const WORD_DIFF_MAX_LINES: usize = 300;

/// Diffs two texts (already without `\r`): lines, then words inside modified blocks.
pub(in crate::editor::ui::diff) fn compute_model(base: Arc<str>, text: Arc<str>) -> DiffModel {
    let hunks = flux_git::diff_lines(&base, &text);
    let old_lines = line_ranges(&base);
    let new_lines = line_ranges(&text);
    let words = hunks
        .iter()
        .map(|hunk| {
            let small =
                hunk.old.len() <= WORD_DIFF_MAX_LINES && hunk.new.len() <= WORD_DIFF_MAX_LINES;
            if hunk.kind() != HunkKind::Modified || !small {
                return BlockWords::default();
            }
            let old = block(&base, &old_lines, &hunk.old);
            let new = block(&text, &new_lines, &hunk.new);
            let (removed, added) = flux_git::diff_words(old, new);
            BlockWords {
                old: line_spans(old, &removed),
                new: line_spans(new, &added),
            }
        })
        .collect();
    DiffModel {
        base,
        text,
        hunks,
        words,
    }
}

/// Text without `\r` before `\n`: the gutter, the commit and the viewer compare lines this way.
pub(in crate::editor::ui::diff) fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// Byte ranges of the lines, each with its line break.
pub(in crate::editor::ui::diff) fn line_ranges(text: &str) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut start = 0;
    for (at, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            ranges.push(start..at + 1);
            start = at + 1;
        }
    }
    if start < text.len() {
        ranges.push(start..text.len());
    }
    ranges
}

/// The lines `lines` of a text, as one string slice.
pub(in crate::editor::ui::diff) fn block<'a>(
    text: &'a str,
    ranges: &[Range<usize>],
    lines: &Range<u32>,
) -> &'a str {
    let first = ranges.get(lines.start as usize);
    let last = (lines.end as usize)
        .checked_sub(1)
        .and_then(|last| ranges.get(last));
    match (first, last) {
        (Some(first), Some(last)) if !lines.is_empty() => &text[first.start..last.end],
        _ => "",
    }
}

/// Byte ranges of a block → (line in the block, character columns), split at line breaks; the
/// breaks themselves aren't marked.
fn line_spans(block: &str, ranges: &[Range<usize>]) -> Vec<(u32, Range<usize>)> {
    let lines = line_ranges(block);
    let mut spans = Vec::new();
    for range in ranges {
        let first = lines.partition_point(|line| line.end <= range.start);
        for (index, line) in lines.iter().enumerate().skip(first) {
            if line.start >= range.end {
                break;
            }
            let content_end = if block[line.clone()].ends_with('\n') {
                line.end - 1
            } else {
                line.end
            };
            let start = range.start.max(line.start);
            let end = range.end.min(content_end);
            if start >= end {
                continue;
            }
            let column = block[line.start..start].chars().count();
            let width = block[start..end].chars().count();
            spans.push((index as u32, column..column + width));
        }
    }
    spans
}

/// The line of the other side that corresponds to (fractional) line `line` of one side: the same
/// distance from the nearest block above; inside a block, the same share of it. `from_old` — `line`
/// is a HEAD line.
pub(in crate::editor::ui::diff) fn map_line(hunks: &[Hunk], line: f32, from_old: bool) -> f32 {
    let mut delta = 0.;
    for hunk in hunks {
        let (from, to) = if from_old {
            (&hunk.old, &hunk.new)
        } else {
            (&hunk.new, &hunk.old)
        };
        if line < from.start as f32 {
            break;
        }
        if line < from.end as f32 {
            let share = (line - from.start as f32) / from.len() as f32;
            return to.start as f32 + share * to.len() as f32;
        }
        delta = to.end as f32 - from.end as f32;
    }
    (line + delta).max(0.)
}

/// Where a follower scrolls (pixels) when the leader is at `leader`: the line in the middle of the
/// view maps through the blocks, so a block stays in sight on both sides; at its top or its bottom,
/// the leader takes the follower to its own top or bottom.
pub(in crate::editor::ui::diff) fn follow(
    hunks: &[Hunk],
    leader: f32,
    leader_max: f32,
    follower_max: f32,
    height: f32,
    from_old: bool,
) -> f32 {
    let lh = theme::LINE_HEIGHT;
    if leader <= 0. {
        return 0.;
    }
    if leader >= leader_max {
        return follower_max;
    }
    let middle = (leader + height / 2.) / lh;
    (map_line(hunks, middle, from_old) * lh - height / 2.).clamp(0., follower_max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::ui::diff::{UnifiedLine, build_unified};

    fn hunk(old: Range<u32>, new: Range<u32>) -> Hunk {
        Hunk { old, new }
    }

    #[test]
    fn lines_map_through_the_blocks() {
        // Line 1 modified into two lines, line 4 deleted, two lines added after line 6.
        let hunks = vec![hunk(1..2, 1..3), hunk(4..5, 5..5), hunk(7..7, 7..9)];
        // Before the first block: the same line.
        assert_eq!(map_line(&hunks, 0.5, true), 0.5);
        // Inside a block: the same share of the other block.
        assert_eq!(map_line(&hunks, 1.5, true), 2.);
        assert_eq!(map_line(&hunks, 2.0, false), 1.5);
        // Between blocks: shifted by what the blocks above added.
        assert_eq!(map_line(&hunks, 3., true), 4.);
        assert_eq!(map_line(&hunks, 4., false), 3.);
        // A deleted line maps to where it was; the line after it, past it.
        assert_eq!(map_line(&hunks, 4.5, true), 5.);
        assert_eq!(map_line(&hunks, 5., true), 5.);
        // Added lines map to the place they were inserted at.
        assert_eq!(map_line(&hunks, 8., false), 7.);
        assert_eq!(map_line(&hunks, 7., true), 9.);
        assert_eq!(map_line(&hunks, 10., true), 12.);
        assert_eq!(map_line(&[], 3.25, false), 3.25);
    }

    #[test]
    fn the_follower_keeps_the_middle_and_the_edges() {
        let lh = theme::LINE_HEIGHT;
        // The whole file deleted: at the top, both sides are at the top.
        let deleted = vec![hunk(0..1, 0..0)];
        assert_eq!(follow(&deleted, 0., 0., lh, 10. * lh, false), 0.);
        // Ten lines inserted at line 10; a view ten lines tall.
        let inserted = vec![hunk(10..10, 10..20)];
        let (height, left_max, right_max) = (10. * lh, 99. * lh, 109. * lh);
        // Left line 10 in the middle: right line 20 in the middle.
        let y = follow(&inserted, 5. * lh, left_max, right_max, height, true);
        assert_eq!(y, 15. * lh);
        // Back the other way.
        assert_eq!(
            follow(&inserted, 15. * lh, right_max, left_max, height, false),
            5. * lh
        );
        // The bottom takes the follower to its bottom.
        assert_eq!(
            follow(&inserted, left_max, left_max, right_max, height, true),
            right_max
        );
    }

    #[test]
    fn changed_words_become_columns_of_lines() {
        let block = "let ab = 1;\nfoo(ab)\n";
        // "ab" in the first line, "foo(ab" spanning to the second, and the break between them.
        let spans = line_spans(block, &[4..6, 11..18]);
        assert_eq!(spans, vec![(0, 4..6), (1, 0..6)]);
        // Columns count characters, not bytes.
        let spans = line_spans("привет мир\n", std::slice::from_ref(&(13..19)));
        assert_eq!(spans, vec![(0, 7..10)]);
    }

    #[test]
    fn the_unified_text_shows_old_lines_then_new() {
        let base = "a\nb\nc\n";
        let text = "a\nB\nc\nd\n";
        let hunks = flux_git::diff_lines(base, text);
        assert_eq!(hunks, vec![hunk(1..2, 1..2), hunk(3..3, 3..4)]);
        let unified = build_unified(base, text, &hunks);
        assert_eq!(unified.text, "a\nb\nB\nc\nd");
        assert_eq!(
            unified.lines,
            vec![
                UnifiedLine::Context { old: 0, new: 0 },
                UnifiedLine::Removed { old: 1, hunk: 0 },
                UnifiedLine::Added { new: 1, hunk: 0 },
                UnifiedLine::Context { old: 2, new: 2 },
                UnifiedLine::Added { new: 3, hunk: 1 },
            ]
        );
        assert_eq!(unified.hunk_starts, vec![1, 4]);
        assert_eq!(unified.line_of_new(2), 3);
        assert_eq!(unified.new_line_of(1, &hunks), 1);
        assert_eq!(unified.new_line_of(4, &hunks), 3);
    }

    #[test]
    fn modified_blocks_get_changed_words() {
        let model = compute_model("a\nlet x = 1;\nz\n".into(), "a\nlet y = 1;\nz\n".into());
        assert_eq!(model.hunks, vec![hunk(1..2, 1..2)]);
        assert_eq!(
            model.words,
            vec![BlockWords {
                old: vec![(0, 4..5)],
                new: vec![(0, 4..5)],
            }]
        );
        // Line breaks don't matter: the working copy is compared without `\r`.
        assert_eq!(normalize("a\r\nb\r\n"), "a\nb\n");
    }
}
