//! The thumbs: their alpha, holding and fading.

use std::time::Instant;

use gpui::{App, Entity};

use crate::editor::Editor;

/// The track keeps this far from the ends of the lane.
pub(in crate::editor::ui::scrollbar) const TRACK_MARGIN: f32 = 2.;

/// The thumb: this far from the lane's sides; at least this long.
pub(in crate::editor::ui::scrollbar) const THUMB_INSET: f32 = 2.;

/// A field's thumb over the text: its width, and the strip at the edge where the mouse shows it.
pub(in crate::editor::ui::scrollbar) const FIELD_THUMB: f32 = 6.;

pub(in crate::editor::ui::scrollbar) const FIELD_STRIP: f32 = 10.;

/// The sideways thumb: its thickness, the strip at the bottom where the mouse shows it.
pub(in crate::editor::ui::scrollbar) const BOTTOM_THUMB: f32 = 7.;

pub(in crate::editor::ui::scrollbar) const BOTTOM_STRIP: f32 = 12.;

/// Redraws the editor when its thumbs are due to fade: one task, sleeping until the latest due
/// time (scrolling keeps moving it).
pub(in crate::editor::ui::scrollbar) fn schedule_fade(
    editor: &Entity<Editor>,
    due: Instant,
    cx: &mut App,
) {
    let start = editor.update(cx, |editor, _| {
        let state = &mut editor.scrollbar;
        state.hide_due = Some(state.hide_due.map_or(due, |known| known.max(due)));
        !std::mem::replace(&mut state.hide_running, true)
    });
    if !start {
        return;
    }
    let weak = editor.downgrade();
    let task = cx.spawn(async move |cx| {
        loop {
            let Ok(due) = weak.read_with(cx, |editor, _| editor.scrollbar.hide_due) else {
                return;
            };
            let now = Instant::now();
            match due {
                Some(due) if due > now => cx.background_executor().timer(due - now).await,
                _ => break,
            }
        }
        weak.update(cx, |editor, cx| {
            editor.scrollbar.hide_due = None;
            editor.scrollbar.hide_running = false;
            cx.notify();
        })
        .ok();
    });
    editor.update(cx, |editor, _| editor.scrollbar.hide_task = Some(task));
}
