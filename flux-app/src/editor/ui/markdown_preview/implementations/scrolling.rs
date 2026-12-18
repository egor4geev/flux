//! Scrolling the preview: steps, glides, revealing the text.

use std::time::Instant;

use gpui::{Context, ListOffset, ListState, Window, px};

use crate::base::motion;
use crate::base::settings::MarkdownLayout;
use crate::editor::Editor;
use crate::editor::ui::markdown_preview::{
    Jump, ListGlide, MarkdownState, ScrollHow, same_offset, set_layout,
};

/// One step of ↑ / ↓ in Preview Only.
pub(in crate::editor::ui::markdown_preview) const SCROLL_STEP: f32 = 46.;

/// The preview's scrolling in Preview Only: ↑ / ↓ step at once (the keys repeat), the jumps
/// glide ([`glide`]).
pub(in crate::editor::ui::markdown_preview) fn scroll(
    editor: &mut Editor,
    how: ScrollHow,
    cx: &mut Context<Editor>,
) {
    let Some(state) = &mut editor.markdown else {
        return;
    };
    let list = state.list.clone();
    let page = (list.viewport_bounds().size.height - px(SCROLL_STEP)).max(px(SCROLL_STEP));
    match how {
        ScrollHow::By(step) => list.scroll_by(px(step)),
        ScrollHow::Page(direction) => glide(state, Jump::By(f32::from(page) * direction)),
        ScrollHow::Top => glide(state, Jump::To(ListOffset::default())),
        ScrollHow::Bottom => glide(
            state,
            Jump::To(ListOffset {
                item_ix: list.item_count(),
                offset_in_item: px(0.),
            }),
        ),
    }
    cx.notify();
}

/// Starts a jump of the preview gliding ([`ListGlide`]). A jump during another counts from where
/// that one goes; a way longer than a screen jumps most of it and glides the last screen, where
/// the eye can follow the text (as the editor's jumps do). Off: the list is there at once.
pub(in crate::editor::ui::markdown_preview) fn glide(state: &mut MarkdownState, jump: Jump) {
    let list = state.list.clone();
    let current = list.logical_scroll_top();
    let ahead = state
        .glide
        .take()
        .filter(|glide| same_offset(glide.shown, current))
        .map_or(0., |glide| glide.total - glide.done);
    if !motion::enabled() {
        match jump {
            Jump::By(distance) => list.scroll_by(px(ahead + distance)),
            Jump::To(target) => list.scroll_to(target),
        }
        return;
    }
    let (total, target) = match jump {
        Jump::By(distance) => (ahead + distance, None),
        Jump::To(target) => {
            // The way in the list's pixels (items not drawn yet count as nothing: the glide lands
            // on the place whatever it was).
            let top = |list: &ListState| -f32::from(list.scroll_px_offset_for_scrollbar().y);
            let max = f32::from(list.max_offset_for_scrollbar().height);
            let from = top(&list);
            let to = if target.item_ix >= list.item_count() {
                max
            } else {
                list.scroll_to(target);
                let to = top(&list).min(max);
                list.scroll_to(current);
                to
            };
            let limit = f32::from(list.viewport_bounds().size.height).max(SCROLL_STEP);
            let way = (to - from).clamp(-limit, limit);
            if way != to - from {
                list.set_offset_from_scrollbar(gpui::point(px(0.), px(-(to - way).max(0.))));
            }
            (way, Some(target))
        }
    };
    if total.abs() < 0.5 {
        if let Some(target) = target {
            list.scroll_to(target);
        }
        return;
    }
    state.glide = Some(ListGlide {
        total,
        done: 0.,
        target,
        since: Instant::now(),
        shown: list.logical_scroll_top(),
    });
}

/// Moves the preview's glide on to this frame, asking for the next one while it runs.
pub(in crate::editor::ui::markdown_preview) fn advance_glide(
    state: &mut MarkdownState,
    window: &Window,
) {
    let Some(glide) = &mut state.glide else {
        return;
    };
    let list = &state.list;
    if !same_offset(list.logical_scroll_top(), glide.shown) {
        state.glide = None;
        return;
    }
    let (t, done) = motion::SCROLL.at(glide.since.elapsed());
    if done {
        match glide.target {
            Some(target) => list.scroll_to(target),
            None => list.scroll_by(px(glide.total - glide.done)),
        }
        state.glide = None;
        return;
    }
    let travelled = glide.total * t;
    list.scroll_by(px(travelled - glide.done));
    glide.done = travelled;
    glide.shown = list.logical_scroll_top();
    window.request_animation_frame();
}

/// How far the pane that came with the last switch of layout has faded in — the preview from
/// Editor Only, the text from Preview Only — and from which layout; `None` once in place.
pub(in crate::editor::ui::markdown_preview) fn arriving(
    editor: &mut Editor,
    window: &Window,
) -> Option<(MarkdownLayout, f32)> {
    let state = editor.markdown.as_mut()?;
    let (since, from) = state.switched?;
    let value = motion::animate(since, motion::FADE, window);
    if value >= 1. {
        state.switched = None;
        return None;
    }
    Some((from, value))
}

/// Preview Only → Editor and Preview, letting the command that needs the text go on.
pub(in crate::editor::ui::markdown_preview) fn reveal_text(
    editor: &mut Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    set_layout(editor, MarkdownLayout::Split, window, cx);
    cx.propagate();
}
