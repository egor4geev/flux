//! The mouse on the scrollbar: dragging, clicking the track, going to a mark.

use std::rc::Rc;
use std::time::Instant;

use gpui::{
    App, DispatchPhase, Entity, EntityId, MouseButton, MouseDownEvent, MouseExitEvent,
    MouseMoveEvent, MouseUpEvent, Window,
};

use crate::Editor;
use crate::model::scrollbar::{Drag, Kind, MarkKind, PixelMark, Thumb, marks_at};
use crate::ui::scrollbar::{Geometry, ScrollbarState, click_jumps, hover_at};

/// A press on the thumb that moves less than this is a click (a mark under the thumb is visited).
const CLICK_SLOP: f32 = 3.;

// --- Mouse ---

/// The mouse handlers of one frame: drags and clicks of the thumbs, clicks on marks and on the
/// track, the marks under the mouse. The scrollbar is the view's that is drawn: of an editor in
/// sight twice, each view has its own.
pub(in crate::ui::scrollbar) fn listen(
    editor: &Entity<Editor>,
    geometry: Rc<Geometry>,
    window: &mut Window,
    cx: &App,
) {
    let host = editor.read(cx).host;
    window.on_mouse_event({
        let editor = editor.clone();
        let geometry = geometry.clone();
        move |event: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                return;
            }
            if within(&editor, host, cx, |cx| {
                mouse_down(&editor, &geometry, event, window, cx)
            }) {
                cx.stop_propagation();
            }
        }
    });
    window.on_mouse_event({
        let editor = editor.clone();
        let geometry = geometry.clone();
        move |event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            if within(&editor, host, cx, |cx| {
                mouse_move(&editor, &geometry, event, window, cx)
            }) {
                cx.stop_propagation();
            }
        }
    });
    window.on_mouse_event({
        let editor = editor.clone();
        let geometry = geometry.clone();
        move |event: &MouseUpEvent, phase, _, cx| {
            if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                return;
            }
            if within(&editor, host, cx, |cx| mouse_up(&editor, &geometry, cx)) {
                cx.stop_propagation();
            }
        }
    });
    window.on_mouse_event({
        let editor = editor.clone();
        move |_: &MouseExitEvent, _, _, cx| {
            within(&editor, host, cx, |cx| mouse_exit(&editor, cx));
        }
    });
}

/// Does `f` with the view `host` draws in front, then the one that was there is back.
fn within<R>(
    editor: &Entity<Editor>,
    host: Option<EntityId>,
    cx: &mut App,
    f: impl FnOnce(&mut App) -> R,
) -> R {
    let was = editor.update(cx, |editor, _| editor.enter(host));
    let result = f(cx);
    editor.update(cx, |editor, _| editor.enter(was));
    result
}

/// The end of a drag: `true` — there was one.
fn mouse_up(editor: &Entity<Editor>, geometry: &Geometry, cx: &mut App) -> bool {
    let drag = editor.update(cx, |editor, cx| {
        let state = &mut editor.scrollbar;
        let drag = state.drag.take();
        if let Some(drag) = drag {
            // The thumb stays a while after the drag, as after scrolling.
            let now = Instant::now();
            if drag.vertical {
                state.shown_v = Some(now);
            } else {
                state.shown_h = Some(now);
            }
            cx.notify();
        }
        drag
    });
    let Some(drag) = drag else {
        return false;
    };
    // A press on the thumb that didn't move is a click: a mark under it is visited.
    if drag.vertical
        && !drag.moved
        && geometry.kind == Kind::Document
        && let Some(mark) = marks_at(&geometry.marks, drag.origin).first()
    {
        go_to_mark(editor, mark, cx);
    }
    true
}

fn mouse_exit(editor: &Entity<Editor>, cx: &mut App) {
    editor.update(cx, |editor, cx| {
        let state = &mut editor.scrollbar;
        if state.drag.is_none() && (state.over_v || state.over_h || state.hover.is_some()) {
            leave(state);
            cx.notify();
        }
    });
}

/// The mouse left the lane and the bottom strip: the thumbs fade after a while, as after scrolling.
fn leave(state: &mut ScrollbarState) {
    let now = Instant::now();
    if state.over_v {
        state.shown_v = Some(now);
    }
    if state.over_h {
        state.shown_h = Some(now);
    }
    state.over_v = false;
    state.over_h = false;
    state.hover = None;
}

/// A press on the lane or a thumb: `true` — taken (the text doesn't get it).
fn mouse_down(
    editor: &Entity<Editor>,
    geometry: &Geometry,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let y = f32::from(event.position.y);
    let x = f32::from(event.position.x);
    if geometry.lane_hitbox.is_hovered(window) {
        let on_thumb = geometry.vertical.filter(|thumb| thumb.contains(y));
        match geometry.kind {
            // A field's strip lies over the text: only its thumb takes a press.
            Kind::Field => {
                let Some(thumb) = on_thumb else {
                    return false;
                };
                start_drag(editor, true, y - thumb.start, y, false, cx);
            }
            Kind::Document => {
                if let Some(thumb) = on_thumb {
                    start_drag(editor, true, y - thumb.start, y, false, cx);
                } else if let Some(mark) = marks_at(&geometry.marks, y).first() {
                    go_to_mark(editor, mark, cx);
                } else if let Some(thumb) = geometry.vertical {
                    click_track(editor, &thumb, true, y, geometry.page, event, cx);
                }
            }
        }
        return true;
    }
    if let Some((_, hitbox, thumb)) = &geometry.bottom
        && hitbox.is_hovered(window)
        && thumb.contains(x)
    {
        start_drag(editor, false, x - thumb.start, x, false, cx);
        return true;
    }
    false
}

fn start_drag(
    editor: &Entity<Editor>,
    vertical: bool,
    grab: f32,
    origin: f32,
    moved: bool,
    cx: &mut App,
) {
    editor.update(cx, |editor, cx| {
        editor.scrollbar.drag = Some(Drag {
            vertical,
            grab,
            origin,
            moved,
        });
        editor.scrollbar.hover = None;
        cx.notify();
    });
}

/// A press on the track beside the thumb: a page towards it, as macOS does; ⌥ — or macOS's "Jump to
/// the spot that's clicked" — puts the thumb's middle there and keeps dragging it.
fn click_track(
    editor: &Entity<Editor>,
    thumb: &Thumb,
    vertical: bool,
    at: f32,
    page: f32,
    event: &MouseDownEvent,
    cx: &mut App,
) {
    let jump = click_jumps() != event.modifiers.alt;
    if jump {
        let scroll = thumb.scroll_for(at - thumb.len / 2.);
        set_scroll(editor, vertical, scroll, cx);
        start_drag(editor, vertical, thumb.len / 2., at, true, cx);
        return;
    }
    let towards = if at < thumb.start { -1. } else { 1. };
    if !vertical {
        let scroll = (editor.read(cx).scroll.x + towards * page).clamp(0., thumb.max_scroll);
        return set_scroll(editor, vertical, scroll, cx);
    }
    // A page glides, as Page Down does: from where a glide on its way is going, so quick clicks
    // add up. A jump to the spot and a drag follow the mouse at once.
    editor.update(cx, |editor, cx| {
        let scroll = (editor.scroll_destination() + towards * page).clamp(0., thumb.max_scroll);
        editor.autoscroll = None;
        editor.glide_to(scroll);
        cx.notify();
    });
}

fn set_scroll(editor: &Entity<Editor>, vertical: bool, scroll: f32, cx: &mut App) {
    editor.update(cx, |editor, cx| {
        if vertical {
            editor.scroll.y = scroll;
        } else {
            editor.scroll.x = scroll;
        }
        editor.autoscroll = None;
        cx.notify();
    });
}

/// The mouse moved: a thumb being dragged follows it; otherwise the lane notes whether the mouse
/// is over it and which marks are under it. `true` — taken (a drag: the text doesn't hover).
fn mouse_move(
    editor: &Entity<Editor>,
    geometry: &Geometry,
    event: &MouseMoveEvent,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let over_v = geometry.lane_hitbox.is_hovered(window);
    let over_h = geometry
        .bottom
        .as_ref()
        .is_some_and(|(_, hitbox, _)| hitbox.is_hovered(window));
    let drag = editor.read(cx).scrollbar.drag;
    if let Some(drag) = drag {
        if event.pressed_button != Some(MouseButton::Left) {
            // The button went up outside the window.
            editor.update(cx, |editor, cx| {
                editor.scrollbar.drag = None;
                cx.notify();
            });
            return false;
        }
        let (thumb, at) = if drag.vertical {
            (geometry.vertical, f32::from(event.position.y))
        } else {
            (
                geometry.bottom.as_ref().map(|(_, _, thumb)| *thumb),
                f32::from(event.position.x),
            )
        };
        if let Some(thumb) = thumb {
            set_scroll(editor, drag.vertical, thumb.scroll_for(at - drag.grab), cx);
        }
        editor.update(cx, |editor, _| {
            let state = &mut editor.scrollbar;
            // Where the mouse is when the drag ends: leaving the lane then starts the fade.
            state.over_v = over_v;
            state.over_h = over_h;
            if let Some(drag) = &mut state.drag
                && (at - drag.origin).abs() > CLICK_SLOP
            {
                drag.moved = true;
            }
        });
        return true;
    }
    let hover = (over_v && geometry.kind == Kind::Document)
        .then(|| {
            let y = f32::from(event.position.y);
            hover_at(editor, &geometry.marks, geometry.lane.left(), y, cx)
        })
        .flatten();
    editor.update(cx, |editor, cx| {
        let state = &mut editor.scrollbar;
        if state.over_v == over_v && state.over_h == over_h && state.hover == hover {
            return;
        }
        let (was_v, was_h) = (state.over_v, state.over_h);
        if was_v && !over_v || was_h && !over_h {
            let now = Instant::now();
            if was_v && !over_v {
                state.shown_v = Some(now);
            }
            if was_h && !over_h {
                state.shown_h = Some(now);
            }
        }
        state.over_v = over_v;
        state.over_h = over_h;
        state.hover = hover;
        cx.notify();
    });
    false
}

/// A click on a mark: the caret goes to what it marks (no selection, as IntelliJ's stripe does); a
/// problem's message goes to the status bar, as with F2.
fn go_to_mark(editor: &Entity<Editor>, mark: &PixelMark, cx: &mut App) {
    editor.update(cx, |editor, cx| {
        let pos = mark.target.min(editor.document.text().len_chars());
        editor.select_range(pos..pos, cx);
        if let MarkKind::Problem(_) = mark.kind
            && let Some(summary) = editor.diagnostics.at(pos).first().map(|d| d.summary())
        {
            editor.show_status(summary.into(), cx);
        }
    });
}
