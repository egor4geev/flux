//! The keyboard in a dialog: Tab and ⇧Tab walk its controls, ↵ and Space press the one with the ring.

use gpui::prelude::*;
use gpui::{App, Div, FocusHandle, KeyBinding, MouseButton, NoAction, Stateful, Window, actions};

use crate::components as ui;
use crate::theme::UiColors;

actions!(
    sheet,
    [
        /// Tab: to the next control of the dialog.
        FocusNext,
        /// ⇧Tab: to the previous one.
        FocusPrevious,
    ]
);

/// The key context of a dialog, beside its own.
pub(in crate::ui::sheet) const SHEET: &str = "Sheet";

/// The key context of a control Tab stops at.
const CONTROL: &str = "SheetControl";

/// The window under a dialog may have stops of its own: so many are passed by.
const PASSED: usize = 400;

pub fn init(cx: &mut App) {
    crate::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("tab", FocusNext, Some(SHEET)),
            KeyBinding::new("shift-tab", FocusPrevious, Some(SHEET)),
            // ↵ is the main button's everywhere but on a control: there it presses the control.
            KeyBinding::new("enter", NoAction {}, Some(CONTROL)),
        ],
    );
}

/// The dialog's `frame` with Tab and ⇧Tab walking around its controls and never out of it.
pub(in crate::ui::sheet) fn walked(frame: Div, dialog: &FocusHandle) -> Div {
    let (next, previous) = (dialog.clone(), dialog.clone());
    frame
        .on_action(move |_: &FocusNext, window, cx| walk(&next, true, window, cx))
        .on_action(move |_: &FocusPrevious, window, cx| walk(&previous, false, window, cx))
}

fn walk(dialog: &FocusHandle, forward: bool, window: &mut Window, cx: &mut App) {
    let before = window.focused(cx);
    for _ in 0..PASSED {
        if forward {
            window.focus_next();
        } else {
            window.focus_prev();
        }
        if dialog.contains_focused(window, cx) {
            return;
        }
    }
    // A dialog without controls.
    if let Some(before) = before {
        window.focus(&before);
    }
}

/// `control` as a stop of Tab: with the ring while it has the focus, which only the keyboard gives it.
pub(in crate::ui::sheet) fn stop(control: Stateful<Div>, ui: UiColors) -> Stateful<Div> {
    control
        .key_context(CONTROL)
        .tab_index(0)
        .focus(move |style| style.shadow(ui::focus_ring_at(ui, 1., false)))
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
}
