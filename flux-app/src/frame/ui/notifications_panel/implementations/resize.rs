use gpui::prelude::*;
use gpui::{CursorStyle, div, px};

use crate::base::components::{self as ui, GAP};
use crate::base::theme::UiColors;
use crate::frame::ui::notifications_panel::DraggedEdge;

const RESIZE_HANDLE_WIDTH: f32 = GAP;

/// Width handle in the gap to the left of the island: an accent line fading in on hover, shown
/// while dragged. Its middle is `center` past the edge (`ui::resize_handle_center`): in the gap
/// between islands, or on the line between Flat panels (part 10.4).
pub(in crate::frame::ui::notifications_panel) fn resize_handle(
    resizing: bool,
    center: f32,
    ui: UiColors,
) -> impl IntoElement {
    div()
        .id("notifications-resize")
        .group("notifications-resize")
        .absolute()
        .top_0()
        .bottom_0()
        .left(px(-(center + RESIZE_HANDLE_WIDTH / 2.)))
        .w(px(RESIZE_HANDLE_WIDTH))
        .py(px(ui::RADIUS_LG))
        .flex()
        .justify_center()
        .cursor(CursorStyle::ResizeLeftRight)
        .on_drag(DraggedEdge, |_, _, _, cx| cx.new(|_| DraggedEdge))
        .child(
            div()
                // An id keeps the fade.
                .id("notifications-resize-line")
                .w(px(2.))
                .h_full()
                .rounded(px(1.))
                .bg(ui.focus_border)
                .when(!resizing, |line| {
                    line.opacity(0.)
                        .group_hover("notifications-resize", |style| style.opacity(1.))
                }),
        )
}
