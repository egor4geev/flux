//! One editor may be in sight twice: a file and its diff in areas side by side (release 0.10.0).
//! Each view lays the text out in its own place, and the mouse works with the one under it.

use std::rc::Rc;

use gpui::{App, Bounds, Entity, MouseDownEvent, MouseMoveEvent, Pixels, Window};

use crate::Editor;
use crate::ui::element::LayoutCache;

/// Gives the editor the layout of a view drawn in `bounds`: now, and again when the mouse comes to
/// this view. While the mouse selects, the view it began in keeps its layout.
pub(in crate::ui::element) fn share_layout(
    editor: &Entity<Editor>,
    layout: LayoutCache,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let layout = Rc::new(layout);
    let (weak, own) = (editor.downgrade(), layout.clone());
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        let here = event.pressed_button.is_none() && bounds.contains(&event.position);
        if phase.capture() && here {
            weak.update(cx, |editor, _| editor.layout = Some(own.clone()))
                .ok();
        }
    });
    let (weak, own) = (editor.downgrade(), layout.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
        if phase.capture() && bounds.contains(&event.position) {
            weak.update(cx, |editor, _| editor.layout = Some(own.clone()))
                .ok();
        }
    });
    editor.update(cx, |editor, _| {
        let shown = editor.layout.as_ref().map(|shown| shown.text_bounds);
        let another = shown.is_some_and(|shown| shown != layout.text_bounds);
        if !(editor.selecting && another) {
            editor.layout = Some(layout);
        }
    });
}
