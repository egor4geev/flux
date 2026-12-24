//! One editor may be in sight twice: a file and its diff in areas side by side (release 0.10.0).
//! Each view lays the text out in its own place; a press brings a view in front, and the wheel
//! scrolls the one under it.

use std::rc::Rc;

use gpui::{App, Bounds, Entity, MouseDownEvent, Pixels, ScrollWheelEvent, Window};

use crate::Editor;
use crate::ui::element::LayoutCache;

/// Gives the editor the layout of a view drawn in `bounds`, and the mouse there to this view.
pub(in crate::ui::element) fn share_layout(
    editor: &Entity<Editor>,
    layout: LayoutCache,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let host = editor.update(cx, |editor, _| {
        editor.layout = Some(Rc::new(layout));
        editor.host
    });
    let pressed = editor.downgrade();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
        if phase.capture() && bounds.contains(&event.position) {
            pressed
                .update(cx, |editor, cx| editor.come_forward(host, cx))
                .ok();
        }
    });
    let scrolled = editor.downgrade();
    window.on_mouse_event(move |event: &ScrollWheelEvent, phase, _, cx| {
        if !phase.capture() || !bounds.contains(&event.position) {
            return;
        }
        let was = scrolled.update(cx, |editor, _| editor.enter(host));
        if let Ok(was) = was
            && was != host
        {
            // The event scrolls this view; then the one with the keyboard is in front again.
            let editor = scrolled.clone();
            cx.defer(move |cx| {
                editor.update(cx, |editor, _| editor.enter(was)).ok();
            });
        }
    });
}
