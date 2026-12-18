//! The thumbs: their alpha, holding and fading.

use std::time::{Duration, Instant};

use gpui::{App, Entity};

use crate::editor::Editor;

/// The track keeps this far from the ends of the lane.
pub(in crate::editor::ui::scrollbar) const TRACK_MARGIN: f32 = 2.;

/// The thumb: this far from the lane's sides; at least this long.
pub(in crate::editor::ui::scrollbar) const THUMB_INSET: f32 = 2.;

pub(in crate::editor::ui::scrollbar) const MIN_THUMB: f32 = 24.;

/// A field's thumb over the text: its width, and the strip at the edge where the mouse shows it.
pub(in crate::editor::ui::scrollbar) const FIELD_THUMB: f32 = 6.;

pub(in crate::editor::ui::scrollbar) const FIELD_STRIP: f32 = 10.;

/// The sideways thumb: its thickness, the strip at the bottom where the mouse shows it.
pub(in crate::editor::ui::scrollbar) const BOTTOM_THUMB: f32 = 7.;

pub(in crate::editor::ui::scrollbar) const BOTTOM_STRIP: f32 = 12.;

/// How long a thumb stays after the editor stops scrolling (or the mouse leaves it), and how long
/// it then fades.
pub(in crate::editor::ui::scrollbar) const HOLD: Duration = Duration::from_millis(1000);

pub(in crate::editor::ui::scrollbar) const FADE: Duration = Duration::from_millis(150);

/// How much of a thumb shows, 0–1: fully while the mouse is over it or drags it (or always, with
/// legacy scroll bars), for `HOLD` after the editor scrolled, then fading out over `FADE`.
pub(in crate::editor::ui::scrollbar) fn thumb_alpha(
    always: bool,
    shown: Option<Instant>,
    now: Instant,
) -> f32 {
    if always {
        return 1.;
    }
    let Some(shown) = shown else {
        return 0.;
    };
    let since = now.saturating_duration_since(shown);
    if since <= HOLD {
        1.
    } else if since < HOLD + FADE {
        1. - (since - HOLD).as_secs_f32() / FADE.as_secs_f32()
    } else {
        0.
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::ui::scrollbar::Thumb;

    #[test]
    fn a_long_document_gets_a_thumb_of_the_minimal_length() {
        let thumb = Thumb::new(0., 300., 600., 2_000_000., 1_000_000.).unwrap();
        assert_eq!(thumb.len, MIN_THUMB);
        assert!((thumb.start - (300. - MIN_THUMB) / 2.).abs() < 1e-3);
        // A track shorter than the minimal thumb: the thumb fills it.
        let tiny = Thumb::new(0., 12., 600., 2400., 0.).unwrap();
        assert_eq!(tiny.len, 12.);
        assert_eq!(tiny.scroll_for(5.), 0.);
    }

    #[test]
    fn thumbs_hold_then_fade() {
        let now = Instant::now();
        assert_eq!(thumb_alpha(false, None, now), 0.);
        assert_eq!(thumb_alpha(true, None, now), 1.);
        assert_eq!(thumb_alpha(false, Some(now), now), 1.);
        let fading = thumb_alpha(false, Some(now), now + HOLD + FADE / 2);
        assert!(fading > 0.4 && fading < 0.6);
        assert_eq!(thumb_alpha(false, Some(now), now + HOLD + FADE), 0.);
    }
}
