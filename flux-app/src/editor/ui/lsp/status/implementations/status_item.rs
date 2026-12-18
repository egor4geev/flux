//! The servers' item in the status bar, opening the popup.

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Corner, Div, MouseButton, Stateful, Window, div, point, px};

use crate::base::components::RADIUS_SM;
use crate::base::theme::UiColors;
use crate::editor::ui::lsp::status::{ANCHOR_GAP, ServersPopup, ShowServers, StatusUi, WIDTH};
use crate::workspace::Workspace;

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

/// Opens the popup above the status item (or closes it, when open).
pub fn toggle(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let store = workspace.lsp.clone();
    let anchor = store.read(cx).status_ui.bounds.get();
    let this = cx.weak_entity();
    workspace.toggle_modal(window, cx, move |window, cx| {
        ServersPopup::new(store, this, window, cx)
    });
    match anchor {
        Some(item) => workspace.anchor_modal_at(
            point(item.left(), item.top() - px(ANCHOR_GAP)),
            Corner::BottomLeft,
        ),
        None => workspace.anchor_modal(crate::base::popup::window_middle(window, WIDTH)),
    }
}
