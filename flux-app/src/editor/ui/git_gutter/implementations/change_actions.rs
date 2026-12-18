//! Going to a change and rolling changes back.

use std::ops::Range;

use flux_core::Rope;
use flux_core::text::line_start;
use flux_git::Hunk;
use gpui::Context;

use crate::base::theme;
use crate::editor::Editor;
use crate::editor::ui::git_gutter::hide_popup;
use crate::i18n::tr;

/// Moves the cursor to the start of the next (previous) change, wrapping around; returns its index.
pub(in crate::editor::ui::git_gutter) fn go_to_change(
    editor: &mut Editor,
    forward: bool,
    cx: &mut Context<Editor>,
) -> Option<usize> {
    let line = {
        let text = editor.document.text();
        text.char_to_line(editor.document.selection().primary().head) as u32
    };
    let text = editor.document.text().clone();
    let hunks = editor.git.exact_hunks(&text);
    let index = next_change(hunks, line, forward)?;
    let line = hunks[index].new.start as usize;
    hide_popup(editor, cx);
    let position = editor.position(line, 0);
    editor.select_range(position..position, cx);
    Some(index)
}

/// The change after (before) `line`, wrapping around.
fn next_change(hunks: &[Hunk], line: u32, forward: bool) -> Option<usize> {
    if hunks.is_empty() {
        return None;
    }
    if forward {
        hunks
            .iter()
            .position(|hunk| hunk.new.start > line)
            .or(Some(0))
    } else {
        hunks
            .iter()
            .rposition(|hunk| hunk.new.end.max(hunk.new.start + 1) <= line)
            .or(Some(hunks.len() - 1))
    }
}

/// ⌥⌘Z: the changes touched by the selections go back to their HEAD lines, in one edit (one undo).
pub(in crate::editor::ui::git_gutter) fn rollback_at_cursors(
    editor: &mut Editor,
    cx: &mut Context<Editor>,
) {
    let ranges: Vec<(u32, u32)> = {
        let text = editor.document.text();
        editor
            .document
            .selection()
            .iter()
            .map(|range| selected_lines(text, range.from(), range.to()))
            .collect()
    };
    let text = editor.document.text().clone();
    let touched: Vec<Hunk> = editor
        .git
        .exact_hunks(&text)
        .iter()
        .filter(|hunk| {
            ranges
                .iter()
                .any(|(first, last)| touches(hunk, *first, *last))
        })
        .cloned()
        .collect();
    if touched.is_empty() {
        return editor.show_status(tr("No changes at the cursor").into(), cx);
    }
    rollback(editor, &touched, cx);
}

/// Replaces the changes' lines with their HEAD lines, in one edit.
pub(in crate::editor::ui::git_gutter) fn rollback(
    editor: &mut Editor,
    hunks: &[Hunk],
    cx: &mut Context<Editor>,
) {
    let Some(base) = editor.git.base.clone() else {
        return;
    };
    let edits = rollback_edits(
        &base,
        editor.document.text(),
        editor.document.line_ending(),
        hunks,
    );
    editor.git.popup = None;
    editor.replace_ranges(edits, cx);
}

/// The edits that put `hunks` (exact for `text`) back to their lines in `base`: character ranges of
/// `text` with their replacement, in order. `ending` is the document's line break.
fn rollback_edits(
    base: &str,
    text: &Rope,
    ending: &str,
    hunks: &[Hunk],
) -> Vec<(Range<usize>, String)> {
    hunks
        .iter()
        .map(|hunk| {
            let start = line_char(text, hunk.new.start);
            let end = line_char(text, hunk.new.end);
            let old = line_span(base, hunk.old.clone());
            let old = match ending {
                "\n" => old.to_string(),
                ending => old.replace('\n', ending),
            };
            (start..end, old)
        })
        .collect()
}

/// Whether a change touches the lines `first..=last` (a deletion — the line right after it).
pub(in crate::editor::ui::git_gutter) fn touches(hunk: &Hunk, first: u32, last: u32) -> bool {
    hunk.new.start <= last && hunk.new.end.max(hunk.new.start + 1) > first
}

/// The lines of the primary cursor's selection.
pub(in crate::editor::ui::git_gutter) fn cursor_lines(editor: &Editor) -> (u32, u32) {
    let text = editor.document.text();
    let primary = editor.document.selection().primary();
    selected_lines(text, primary.from(), primary.to())
}

/// The lines a selection covers; a selection that ends at the start of a line doesn't take it.
fn selected_lines(text: &Rope, from: usize, to: usize) -> (u32, u32) {
    let first = text.char_to_line(from);
    let mut last = text.char_to_line(to);
    if to > from && last > first && line_start(text, last) == to {
        last -= 1;
    }
    (first as u32, last as u32)
}

/// The character where a line starts; past the last line, the end of the text.
pub(in crate::editor::ui::git_gutter) fn line_char(text: &Rope, line: u32) -> usize {
    let line = line as usize;
    if line >= text.len_lines() {
        text.len_chars()
    } else {
        line_start(text, line)
    }
}

/// The lines `range` of a text, with their line breaks.
pub(in crate::editor::ui::git_gutter) fn line_span(text: &str, range: Range<u32>) -> &str {
    let mut starts = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(at, _)| at + 1))
        .chain(std::iter::once(text.len()));
    let start = starts
        .clone()
        .nth(range.start as usize)
        .unwrap_or(text.len());
    let end = starts
        .nth(range.end as usize)
        .unwrap_or(text.len())
        .max(start);
    &text[start.min(text.len())..end.min(text.len())]
}

/// Lines for the popup: tabs expanded, without the final line break.
pub(in crate::editor::ui::git_gutter) fn display_lines(text: &str) -> String {
    let text = text.strip_suffix('\n').unwrap_or(text);
    text.replace('\t', &" ".repeat(theme::TAB_WIDTH))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::ui::git_gutter::{compute, shift_hunks};
    use flux_core::ChangeSet;

    fn hunk(old: Range<u32>, new: Range<u32>) -> Hunk {
        Hunk { old, new }
    }

    #[test]
    fn spans_of_lines() {
        let text = "a\nb\nc";
        assert_eq!(line_span(text, 0..1), "a\n");
        assert_eq!(line_span(text, 1..3), "b\nc");
        assert_eq!(line_span(text, 2..2), "");
        assert_eq!(line_span(text, 3..3), "");
        assert_eq!(line_span("", 0..0), "");
    }

    #[test]
    fn rollback_puts_head_lines_back() {
        let base = "a\nb\nc\nd\ne\n";
        let current = "a\nB\nc\nx\ny\nd\n";
        let text = Rope::from_str(current);
        let hunks = flux_git::diff_lines(base, current);
        // Everything back: the text becomes the base.
        let mut rope = text.clone();
        for (range, old) in rollback_edits(base, &text, "\n", &hunks).into_iter().rev() {
            rope.remove(range.clone());
            rope.insert(range.start, &old);
        }
        assert_eq!(rope.to_string(), base);
        // Only the deletion of "e": it comes back at the end.
        let edits = rollback_edits(base, &text, "\n", &hunks[2..]);
        assert_eq!(edits, vec![(12..12, "e\n".to_string())]);
        // A CRLF document gets CRLF lines back.
        let crlf = Rope::from_str("a\r\nB\r\nc\r\n");
        let hunks = flux_git::diff_lines("a\nb\nc\n", "a\nB\nc\n");
        assert_eq!(
            rollback_edits("a\nb\nc\n", &crlf, "\r\n", &hunks),
            vec![(3..6, "b\r\n".to_string())]
        );
    }

    #[test]
    fn changes_under_the_cursors() {
        // Lines 3–4 modified, a deletion before line 7.
        let modified = hunk(3..5, 3..5);
        let deleted = hunk(8..9, 7..7);
        assert!(touches(&modified, 3, 3));
        assert!(touches(&modified, 4, 6));
        assert!(!touches(&modified, 5, 6));
        assert!(!touches(&modified, 0, 2));
        // A deletion is touched from the line after it.
        assert!(touches(&deleted, 7, 7));
        assert!(!touches(&deleted, 6, 6));
        assert!(!touches(&deleted, 8, 9));
        let text = Rope::from_str("one\ntwo\nthree\n");
        // A selection ending at the start of a line doesn't take that line.
        assert_eq!(selected_lines(&text, 0, 4), (0, 0));
        assert_eq!(selected_lines(&text, 0, 5), (0, 1));
        assert_eq!(selected_lines(&text, 5, 5), (1, 1));
    }

    #[test]
    fn next_and_previous_changes_wrap() {
        let hunks = vec![hunk(1..2, 1..2), hunk(5..5, 6..8), hunk(9..10, 12..12)];
        assert_eq!(next_change(&hunks, 0, true), Some(0));
        assert_eq!(next_change(&hunks, 1, true), Some(1));
        assert_eq!(next_change(&hunks, 12, true), Some(0));
        assert_eq!(next_change(&hunks, 12, false), Some(1));
        assert_eq!(next_change(&hunks, 13, false), Some(2));
        assert_eq!(next_change(&hunks, 0, false), Some(2));
        assert_eq!(next_change(&[], 0, true), None);
    }

    #[test]
    fn blocks_follow_edits_before_they_are_computed_again() {
        let old = Rope::from_str("a\nb\nc\nd\n");
        // A modified block on line 2 ("c"), a deletion before line 3.
        let mut hunks = vec![hunk(2..3, 2..3), hunk(4..5, 3..3)];
        // Two lines typed at the top.
        let changes = ChangeSet::from_changes(old.len_chars(), [(0, 0, Some("x\ny\n".into()))]);
        let mut new = old.clone();
        changes.apply(&mut new);
        shift_hunks(&mut hunks, &old, &new, &changes);
        assert_eq!(hunks, vec![hunk(2..3, 4..5), hunk(4..5, 5..5)]);
        // A line removed inside the block shrinks it.
        let old = new;
        let start = line_start(&old, 4);
        let changes = ChangeSet::from_changes(old.len_chars(), [(start, start + 2, None)]);
        let mut new = old.clone();
        changes.apply(&mut new);
        shift_hunks(&mut hunks, &old, &new, &changes);
        assert_eq!(hunks, vec![hunk(2..3, 4..4), hunk(4..5, 4..4)]);
    }

    #[test]
    fn blocks_are_computed_without_carriage_returns() {
        let hunks = compute("a\nb\n", &Rope::from_str("a\r\nB\r\n"));
        assert_eq!(hunks, vec![hunk(1..2, 1..2)]);
        assert_eq!(display_lines("\tx\n"), "    x");
    }
}
