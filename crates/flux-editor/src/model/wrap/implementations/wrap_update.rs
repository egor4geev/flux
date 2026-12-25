//! Wrapping a document again, the lines on screen first, over frames.

use std::sync::Arc;

use gpui::{App, Font, Pixels, WindowTextSystem};

use crate::Editor;
use crate::model::wrap::{Anchor, WrapParams};
use flux_base::theme;

/// Lines wrapped in a frame when the width changes: a long document wraps the lines on screen at
/// once and the rest over the next frames (100 000 lines of prose take ~80 ms in a release build).
pub(in crate::model::wrap) const LINES_PER_FRAME: usize = 10_000;

/// The code has another size than in the last frame (Settings → Appearance → Interface): the line at
/// the top of the view stays there.
fn keep_top_line(editor: &mut Editor) {
    let Some(before) = editor.layout.as_ref().map(|layout| layout.line_height) else {
        return;
    };
    let now = theme::line_height();
    if f32::from(before) != now {
        editor.scroll.y *= now / f32::from(before);
        editor.glide = None;
    }
}

/// Before the editor's rows are placed (each frame): soft wraps on or off as the editor wants them
/// ([`Editor::soft_wrap_wanted`]), the rows at the width of `params`. When the rows change (a new
/// width, wraps turned on or off), the line at the top of the view stays there — unless the view is
/// about to scroll to the caret anyway.
#[allow(clippy::too_many_arguments)]
pub fn update(
    editor: &mut Editor,
    params: WrapParams,
    visible_rows: usize,
    text_system: &Arc<WindowTextSystem>,
    font: &Font,
    font_size: Pixels,
    cx: &App,
) {
    keep_top_line(editor);
    let wanted = editor.soft_wrap_wanted(cx);
    let top = Anchor::of(&editor.wrap, editor.scroll.y);
    let top_line = top.line;
    // A glide on its way keeps its ends on their lines as well.
    let glide = editor
        .glide
        .filter(|glide| glide.shown == editor.scroll.y)
        .map(|glide| {
            (
                glide,
                Anchor::of(&editor.wrap, glide.from),
                Anchor::of(&editor.wrap, glide.to),
            )
        });
    let was = editor.wrap.enabled();
    editor.wrap.set_enabled(wanted);
    let text = editor.document.text().clone();
    // The lines on screen are wrapped first: from the top one, at most a line per row; and the
    // caret's, where the view may be about to scroll.
    let head = editor
        .document
        .selection()
        .primary()
        .head
        .min(text.len_chars());
    // ⌃⌥W: the caret's row stays where it was on screen.
    let rewrap_caret = editor.rewrap_caret.take();
    let focus = if editor.autoscroll.is_some() || rewrap_caret.is_some() {
        let line = text.char_to_line(head);
        line.saturating_sub(visible_rows)..line + visible_rows
    } else {
        top_line..top_line + visible_rows + 1
    };
    let changed = editor
        .wrap
        .layout(&text, params, focus, text_system, font, font_size)
        || was != wanted;
    if let Some(on_screen) = rewrap_caret.filter(|_| changed && editor.autoscroll.is_none()) {
        let row_top = editor.wrap.row_of(&text, head) as f32 * theme::line_height();
        editor.scroll.y = (row_top - on_screen).max(0.);
        editor.glide = None;
    } else if changed && editor.autoscroll.is_none() {
        editor.scroll.y = top.offset(&editor.wrap);
        if let Some((glide, from, to)) = glide {
            editor.glide = Some(crate::Glide {
                from: from.offset(&editor.wrap),
                to: to.offset(&editor.wrap),
                shown: editor.scroll.y,
                ..glide
            });
        }
    }
}
