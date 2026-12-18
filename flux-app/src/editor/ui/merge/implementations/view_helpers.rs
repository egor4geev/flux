//! Helpers of the view: a file's text, the magic wand, words, the cursor, the scroll.

use std::ops::Range;
use std::path::{Path, PathBuf};

use flux_core::Rope;
use flux_core::text::{line_len, line_start};
use gpui::{App, Entity, Hsla, Point, point};

use crate::base::theme;
use crate::editor::Editor;
use crate::editor::ui::merge::line_ranges;

/// Changed words are looked for only in conflicts up to this many lines a side.
pub(in crate::editor::ui::merge) const WORD_DIFF_MAX_LINES: usize = 300;

// --- The view ---

/// Changed words of a block: (line in the block, character columns).
pub(in crate::editor::ui::merge) type LineSpans = Vec<(u32, Range<usize>)>;

// --- Helpers ---

/// The result as the file gets it: with `\r\n` when the file's lines end so (the tool compares and
/// edits without `\r`).
pub(in crate::editor::ui::merge) fn file_text(result: &str, crlf: bool) -> String {
    if crlf {
        result.replace('\n', "\r\n")
    } else {
        result.to_string()
    }
}

/// The magic wand's merge of one conflict: the sides' word changes merged when they don't touch.
pub(in crate::editor::ui::merge) fn simple_merge(
    base: &str,
    ours: &str,
    theirs: &str,
) -> Option<String> {
    flux_git::merge3::resolve_simple(base, ours, theirs)
}

/// Byte ranges of a block → (line in the block, character columns), split at line breaks.
pub(in crate::editor::ui::merge) fn line_spans(
    block: &str,
    ranges: &[Range<usize>],
) -> Vec<(u32, Range<usize>)> {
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

/// Character ranges of a block's changed words in a document, the block starting at line `first`.
pub(in crate::editor::ui::merge) fn word_ranges(
    text: &Rope,
    first: u32,
    spans: &[(u32, Range<usize>)],
    color: Hsla,
) -> Vec<(Range<usize>, Hsla)> {
    let lines = text.len_lines();
    spans
        .iter()
        .filter_map(|(line, columns)| {
            let line = (first + line) as usize;
            if line >= lines {
                return None;
            }
            let start = line_start(text, line);
            let len = line_len(text, line);
            let range = start + columns.start.min(len)..start + columns.end.min(len);
            (!range.is_empty()).then_some((range, color))
        })
        .collect()
}

pub(in crate::editor::ui::merge) fn cursor_line(editor: &Entity<Editor>, cx: &App) -> usize {
    let editor = editor.read(cx);
    let text = editor.document.text();
    text.char_to_line(editor.document.selection().primary().head)
}

/// The furthest an editor scrolls: until its last line is at the top (as its element clamps).
pub(in crate::editor::ui::merge) fn max_scroll(editor: &Entity<Editor>, cx: &App) -> f32 {
    let lines = editor.read(cx).document.text().len_lines();
    lines.saturating_sub(1) as f32 * theme::LINE_HEIGHT
}

/// Scrolls a follower: no autoscroll of its own this frame, the offset clamped as the editor would.
pub(in crate::editor::ui::merge) fn set_scroll(
    editor: &Entity<Editor>,
    scroll: Point<f32>,
    cx: &mut App,
) {
    let max = max_scroll(editor, cx);
    editor.update(cx, |editor, cx| {
        let scroll = point(scroll.x.max(0.), scroll.y.clamp(0., max));
        if editor.scroll != scroll {
            editor.scroll = scroll;
            editor.autoscroll = None;
            cx.notify();
        }
    });
}

/// The path as the git hub knows it: canonical, or, for a missing file, its canonical directory and
/// its name.
pub(in crate::editor::ui::merge) fn canonical(path: &Path) -> PathBuf {
    if let Ok(path) = flux_platform::path_style::canonicalize(path) {
        return path;
    }
    match (
        path.parent()
            .and_then(|dir| flux_platform::path_style::canonicalize(dir).ok()),
        path.file_name(),
    ) {
        (Some(dir), Some(name)) => dir.join(name),
        _ => path.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::ui::merge::{MergeModel, Side};

    #[test]
    fn the_result_keeps_the_files_line_endings() {
        // The sides come with CRLF; the tool merges them without `\r` and writes CRLF back.
        let text = |s: &str| s.replace("\r\n", "\n");
        let model = MergeModel::new(
            &text("a\r\nx\r\nb\r\n"),
            &text("a\r\nx\r\nB\r\n"),
            &text("A\r\nx\r\nb\r\n"),
        );
        assert_eq!(model.initial, "A\nx\nB\n");
        assert_eq!(file_text(&model.initial, true), "A\r\nx\r\nB\r\n");
        assert_eq!(file_text(&model.initial, false), "A\nx\nB\n");
    }

    #[test]
    fn the_magic_wand_merges_conflicts_of_different_words() {
        // Both sides changed the same line, different words of it.
        let mut model = MergeModel::new(
            "let total = count + 1;\n",
            "let total = amount + 1;\n",
            "let total = count + 2;\n",
        );
        assert_eq!(model.unresolved(), 1);
        let block = &model.blocks[0];
        let merged = simple_merge(
            model.base_text(block),
            model.side_text(block, Side::Left),
            model.side_text(block, Side::Right),
        )
        .expect("different words");
        assert_eq!(merged, "let total = amount + 2;\n");
        model.merged(0, merged, 0..1);
        assert_eq!(model.unresolved(), 0);
        // The same word changed differently stays a conflict.
        assert_eq!(simple_merge("a = 1\n", "a = 2\n", "a = 3\n"), None);
    }

    #[test]
    fn changed_words_become_columns_of_lines() {
        let spans = line_spans("let a = 1;\nlet b = 2;\n", &[4..5, 15..16]);
        assert_eq!(spans, vec![(0, 4..5), (1, 4..5)]);
    }
}
