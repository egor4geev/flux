//! Walking through the controls of Settings with Tab.

use std::sync::atomic::{AtomicBool, Ordering};

use gpui::prelude::*;
use gpui::{Div, FocusHandle, actions};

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

/// Whether to show where the focus is: a page asks for what it draws itself.
pub fn by_keys() -> bool {
    BY_KEYS.load(Ordering::Relaxed)
}

/// Tab and ⇧Tab ([`FocusNext`], [`FocusPrevious`]) walk through the controls drawn in `root`; the window that
/// shows the rows wraps its root in it and binds the keys in its own context.
pub fn keyboard(root: Div) -> Div {
    root.on_action(|_: &FocusNext, window, _| {
        BY_KEYS.store(true, Ordering::Relaxed);
        window.focus_next();
        window.refresh();
    })
    .on_action(|_: &FocusPrevious, window, _| {
        BY_KEYS.store(true, Ordering::Relaxed);
        window.focus_prev();
        window.refresh();
    })
    .capture_any_mouse_down(|_, window, _| {
        if BY_KEYS.swap(false, Ordering::Relaxed) {
            window.refresh();
        }
    })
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
