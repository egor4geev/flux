//! Helpers of the viewer: colors, notes, the cursor and the scroll.

use flux_git::HunkKind;
use gpui::prelude::*;
use gpui::{App, Entity, Hsla, Point, div, point, px};

use crate::base::icons::{IconName, icon};
use crate::base::motion;
use crate::base::theme::{self, UiColors};
use crate::editor::Editor;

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
