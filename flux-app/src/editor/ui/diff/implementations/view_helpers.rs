//! Helpers of the viewer: colors, notes, labels, words, the cursor and the scroll.

use std::ops::Range;
use std::path::{Path, PathBuf};

use flux_core::Rope;
use flux_core::text::{line_len, line_start};
use flux_git::HunkKind;
use gpui::prelude::*;
use gpui::{App, Entity, Hsla, Point, div, point, px};

use crate::base::icons::{IconName, icon};
use crate::base::motion;
use crate::base::theme::{self, UiColors};
use crate::editor::Editor;
use crate::editor::api::DiffSide;
use crate::i18n::{tr, trf};

// --- Helpers ---

/// A block's colors by its kind: its lines' background, and the line marking where a side has none
/// of its lines.
pub(in crate::editor::ui::diff) fn block_colors(kind: HunkKind, ui: &UiColors) -> (Hsla, Hsla) {
    match kind {
        HunkKind::Added => (ui.diff_added_bg, ui.diff_added),
        HunkKind::Deleted => (ui.diff_deleted_bg, ui.diff_deleted),
        HunkKind::Modified => (ui.diff_modified_bg, ui.diff_modified),
    }
}

/// `color` faded out by `t` (0 → 1): its alpha going to nothing.
pub(in crate::editor::ui::diff) fn faded(color: Hsla, t: f32) -> Hsla {
    motion::mix(color, Hsla::transparent_black(), t)
}

/// A centered note in place of a side or the whole view.
pub(in crate::editor::ui::diff) fn note(
    icon_name: IconName,
    text: &str,
    ui: UiColors,
) -> gpui::Div {
    div()
        .flex_1()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .text_color(ui.dim)
        .child(icon(icon_name, ui.dim).size(px(14.)))
        .child(text.to_string())
}

/// The note in place of a side whose file isn't there: "The file doesn't exist in main".
pub(in crate::editor::ui::diff) fn missing_note(side: &DiffSide) -> String {
    match side {
        DiffSide::Revision { label, .. } => trf("The file doesn't exist in {0}", &[label]),
        DiffSide::WorkingCopy => tr("The file doesn't exist in the working tree").to_string(),
        DiffSide::Text { label, .. } => trf("{0}: the file didn't exist", &[label]),
    }
}

/// A side for the tab's title: its label, at most `max_chars` long.
/// `<stash>^1` against `<stash>` (or its untracked files, `<stash>^3`).
pub(in crate::editor::ui::diff) fn is_stash_pair(left: &DiffSide, right: &DiffSide) -> bool {
    let (DiffSide::Revision { rev: base, .. }, DiffSide::Revision { rev, .. }) = (left, right)
    else {
        return false;
    };
    let Some(stash) = base.strip_suffix("^1") else {
        return false;
    };
    rev == stash || rev.strip_suffix("^3") == Some(stash)
}

pub(in crate::editor::ui::diff) fn short_label(side: &DiffSide, max_chars: usize) -> String {
    let label = match side {
        DiffSide::Revision { label, .. } | DiffSide::Text { label, .. } => label.as_str(),
        DiffSide::WorkingCopy => tr("Working copy"),
    };
    if label.chars().count() <= max_chars {
        return label.to_string();
    }
    let mut short: String = label.chars().take(max_chars - 1).collect();
    short.push('…');
    short
}

/// Character ranges of a block's changed words in a document, the block starting at line `first`.
pub(in crate::editor::ui::diff) fn word_ranges(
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

/// The first character of a line; past the last line, the end of the text.
pub(in crate::editor::ui::diff) fn char_of_line(text: &Rope, line: usize) -> usize {
    if line >= text.len_lines() {
        text.len_chars()
    } else {
        text.line_to_char(line)
    }
}

pub(in crate::editor::ui::diff) fn cursor_line(editor: &Entity<Editor>, cx: &App) -> usize {
    let editor = editor.read(cx);
    let text = editor.document.text();
    text.char_to_line(editor.document.selection().primary().head)
}

/// Puts the cursor at the start of a line and centers it, if it is out of view.
pub(in crate::editor::ui::diff) fn move_cursor(editor: &Entity<Editor>, line: usize, cx: &mut App) {
    editor.update(cx, |editor, cx| {
        let position = editor.position(line, 0);
        editor.select_range(position..position, cx);
    });
}

/// The furthest an editor scrolls: until its last line is at the top (as its element clamps).
pub(in crate::editor::ui::diff) fn max_scroll(editor: &Entity<Editor>, cx: &App) -> f32 {
    let lines = editor.read(cx).document.text().len_lines();
    lines.saturating_sub(1) as f32 * theme::LINE_HEIGHT
}

/// Scrolls a follower: no autoscroll of its own this frame, the offset clamped as the editor would.
pub(in crate::editor::ui::diff) fn set_scroll(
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

/// Replaces a read-only editor's whole text, keeping its scroll.
pub(in crate::editor::ui::diff) fn replace_text(editor: &Entity<Editor>, text: &str, cx: &mut App) {
    editor.update(cx, |editor, cx| {
        let scroll = editor.scroll;
        let read_only = editor.read_only;
        editor.read_only = false;
        let end = editor.document.text().len_chars();
        editor.replace_ranges(vec![(0..end, text.to_string())], cx);
        editor.read_only = read_only;
        editor.scroll = scroll;
        editor.autoscroll = None;
    });
}

/// The path as the git hub knows it: canonical, or, for a deleted file, its canonical directory and
/// its name.
pub(in crate::editor::ui::diff) fn canonical(path: &Path) -> PathBuf {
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

    #[test]
    fn word_ranges_are_clamped_to_their_lines() {
        let text = Rope::from_str("one\r\ntwo three\n");
        let ranges = word_ranges(
            &text,
            1,
            &[(0, 4..9), (0, 8..20), (5, 0..1)],
            Hsla::default(),
        );
        let ranges: Vec<Range<usize>> = ranges.into_iter().map(|(range, _)| range).collect();
        // Line 1 starts at character 5 (after "one\r\n").
        assert_eq!(ranges, vec![9..14, 13..14]);
        assert_eq!(char_of_line(&text, 1), 5);
        assert_eq!(char_of_line(&text, 9), text.len_chars());
    }
}
