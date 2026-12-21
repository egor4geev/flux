//! Helpers of the view: a file's text, the magic wand, words, the cursor, the scroll.

use gpui::{App, Entity, Point, point};

use crate::base::theme;
use crate::editor::Editor;
use crate::editor::repository::GitStore;

// --- Helpers ---

pub(in crate::editor::ui::merge) fn cursor_line(editor: &Entity<Editor>, cx: &App) -> usize {
    let editor = editor.read(cx);
    let text = editor.document.text();
    text.char_to_line(editor.document.selection().primary().head)
}

/// Whether `relative` is the only conflicted file remaining in `repo`.
pub(in crate::editor::ui::merge) fn is_last_conflict(
    git: &Entity<GitStore>,
    repo: usize,
    relative: &str,
    cx: &App,
) -> bool {
    git.read(cx)
        .conflicts()
        .iter()
        .all(|change| change.repo != repo || change.relative == relative)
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
