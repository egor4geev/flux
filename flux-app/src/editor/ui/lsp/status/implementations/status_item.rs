//! The servers' item in the status bar, opening the popup.

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, Div, MouseButton, Stateful, div, px};

use crate::base::components::RADIUS_SM;
use crate::base::theme::UiColors;
use crate::editor::ui::lsp::status::{ShowServers, StatusUi};

/// The language server item of the status bar, made clickable: a press opens the servers' popup
/// above it (as a macOS pop-up button), a press while it is open closes it.
pub(crate) fn clickable_status(
    item: Stateful<Div>,
    status_ui: &StatusUi,
    ui: UiColors,
) -> AnyElement {
    let popup_open = status_ui.popup_open.clone();
    let was_open = Rc::new(Cell::new(false));
    let item = item
        .h(px(20.))
        .px_1()
        .rounded(px(RADIUS_SM))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        // The popup's own "press outside" closes it first: the capture phase sees it still open.
        .capture_any_mouse_down({
            let was_open = was_open.clone();
            move |_, _, _| was_open.set(popup_open.get())
        })
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            if !was_open.get() {
                window.dispatch_action(Box::new(ShowServers), cx);
            }
        });
    let bounds = status_ui.bounds.clone();
    div()
        .flex_none()
        .on_children_prepainted(move |children, _, _| bounds.set(children.first().copied()))
        .child(item)
        .into_any_element()
}
