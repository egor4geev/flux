//! Walking through the controls of Settings with Tab.

use std::sync::atomic::{AtomicBool, Ordering};

use gpui::prelude::*;
use gpui::{Bounds, Div, FocusHandle, Pixels, ScrollHandle, Stateful, Window, actions, px};

use crate::theme::UiColors;
use crate::ui::components::focus_ring_at;

actions!(
    params,
    [
        /// Tab: to the next control.
        FocusNext,
        /// ⇧Tab: to the previous one.
        FocusPrevious,
    ]
);

/// The focus came by the keyboard: the controls show it. The mouse leaves no rings behind.
static BY_KEYS: AtomicBool = AtomicBool::new(false);

/// How much of the page stays in sight around the control Tab has led to: with its row.
const AROUND: f32 = 28.;

/// Frames until a control is drawn focused: a field passes the focus on to its text.
const SETTLES: usize = 3;

/// Whether to show where the focus is: a page asks for what it draws itself.
pub fn by_keys() -> bool {
    BY_KEYS.load(Ordering::Relaxed)
}

/// Tab stops at the button and shows it, once the keyboard is what leads.
pub fn by_tab(button: Stateful<Div>, ui: UiColors) -> Stateful<Div> {
    button.focusable().tab_index(0).when(by_keys(), |button| {
        button.focus(move |style| style.shadow(focus_ring_at(ui, 1., false)))
    })
}

/// Tab and ⇧Tab ([`FocusNext`], [`FocusPrevious`]) walk through the controls drawn in `root`, and what scrolls
/// in `scroll` follows them; the window that shows the rows wraps its root in it and binds the keys in its own
/// context.
pub fn keyboard(root: Div, scroll: ScrollHandle) -> Div {
    let back = scroll.clone();
    root.on_action(move |_: &FocusNext, window, _| {
        BY_KEYS.store(true, Ordering::Relaxed);
        window.focus_next();
        follow(scroll.clone(), SETTLES, window);
    })
    .on_action(move |_: &FocusPrevious, window, _| {
        BY_KEYS.store(true, Ordering::Relaxed);
        window.focus_prev();
        follow(back.clone(), SETTLES, window);
    })
    .capture_any_mouse_down(|_, window, _| {
        if BY_KEYS.swap(false, Ordering::Relaxed) {
            window.refresh();
        }
    })
}

/// Brings the focused control into sight once it is drawn, `frames` frames later.
fn follow(scroll: ScrollHandle, frames: usize, window: &mut Window) {
    window.refresh();
    window.on_next_frame(move |window, _| {
        if frames > 0 {
            return follow(scroll, frames - 1, window);
        }
        let Some(control) = window.focused_bounds() else {
            return;
        };
        let (view, offset) = (scroll.bounds(), scroll.offset());
        // The navigation beside the page has the focus.
        if control.right() <= view.left() || control.left() >= view.right() {
            return;
        }
        let y = in_sight(offset.y, scroll.max_offset().height, view, control);
        if y != offset.y {
            scroll.set_offset(gpui::point(offset.x, y));
            window.refresh();
        }
    });
}

/// The scroll offset nearest to `offset` that shows `control` in `view` with some of the page around it.
fn in_sight(
    offset: Pixels,
    farthest: Pixels,
    view: Bounds<Pixels>,
    control: Bounds<Pixels>,
) -> Pixels {
    let (top, bottom) = (control.top() - px(AROUND), control.bottom() + px(AROUND));
    let shift = if top < view.top() || bottom - top > view.size.height {
        top - view.top()
    } else {
        (bottom - view.bottom()).max(px(0.))
    };
    (offset - shift).max(-farthest).min(px(0.))
}

/// ⇧Tab in a field: past `stop`, which stands before it and only leads into it.
pub(in crate::ui::params) fn back_from(field: Div, stop: FocusHandle) -> Div {
    field.on_action(move |_: &FocusPrevious, window, _| {
        BY_KEYS.store(true, Ordering::Relaxed);
        window.focus(&stop);
        window.focus_prev();
        window.refresh();
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, size};

    #[test]
    fn a_control_past_the_edge_comes_into_sight_and_no_farther() {
        let rect =
            |top: f32, height: f32| Bounds::new(point(px(0.), px(top)), size(px(100.), px(height)));
        let view = rect(100., 400.);
        let at = |offset: f32, control| in_sight(px(offset), px(1000.), view, control);
        // In sight already: the page stays.
        assert_eq!(at(-200., rect(300., 26.)), px(-200.));
        // Below the edge: its bottom and a little more.
        assert_eq!(at(-200., rect(520., 26.)), px(-274.));
        // Above it, after ⇧Tab.
        assert_eq!(at(-200., rect(60., 26.)), px(-132.));
        // The ends of the page.
        assert_eq!(at(0., rect(90., 26.)), px(0.));
        assert_eq!(at(-990., rect(560., 26.)), px(-1000.));
        // Higher than the page: from its beginning.
        assert_eq!(at(0., rect(300., 900.)), px(-172.));
    }
}
