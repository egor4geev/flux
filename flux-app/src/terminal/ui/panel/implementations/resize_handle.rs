//! The handle on the panel's top edge that changes its height.

use gpui::prelude::*;
use gpui::{CursorStyle, div, px};

use crate::base::components::{GAP, RADIUS_LG};
use crate::base::theme::UiColors;
use crate::terminal::ui::panel::DraggedEdge;

/// The height handle occupies the gap between the editor island and the panel: from the island's
/// border (1 px) for the height of the gap; between Flat panels it straddles their line
/// (`ui::resize_handle_center`).
const RESIZE_HANDLE_HEIGHT: f32 = GAP;

const RESIZE_GROUP: &str = "terminal-panel-resize";

/// The panel's top edge, in the gap between islands: an accent line on hover and while dragged.
/// Its middle is `center` past the edge (`ui::resize_handle_center`): in the gap between islands,
/// or on the line between Flat panels (part 10.4).
pub(in crate::terminal::ui::panel) fn resize_handle(
    resizing: bool,
    center: f32,
    ui: UiColors,
) -> impl IntoElement {
    div()
        .id("terminal-panel-resize")
        .group(RESIZE_GROUP)
        .absolute()
        .top(px(-(center + RESIZE_HANDLE_HEIGHT / 2.)))
        .left_0()
        .right_0()
        .h(px(RESIZE_HANDLE_HEIGHT))
        .px(px(RADIUS_LG))
        .flex()
        .items_center()
        .cursor(CursorStyle::ResizeUpDown)
        .on_drag(DraggedEdge, |_, _, _, cx| cx.new(|_| DraggedEdge))
        // With an id, the line fades in and out under the pointer.
        .child(
            div()
                .id("line")
                .w_full()
                .h(px(2.))
                .rounded(px(1.))
                .bg(ui.focus_border)
                .when(!resizing, |line| {
                    line.opacity(0.)
                        .group_hover(RESIZE_GROUP, |style| style.opacity(1.))
                }),
        )
}
