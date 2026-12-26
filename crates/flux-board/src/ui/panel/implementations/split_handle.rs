use gpui::prelude::*;
use gpui::{AnyElement, CursorStyle, MouseButton, SharedString, div, px};

use crate::ui::panel::{BoardCommand, BoardCommandCallback, BoardRenderContext};

const HANDLE_GROUP: &str = "board-split-handle";

/// Renders the interactive resize divider between the conversation and the open board.
pub(in crate::ui::panel) fn render_split_handle(
    vertical: bool,
    dragging: bool,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
) -> AnyElement {
    let ui = ctx.ui;
    let on_start = on_cmd.clone();
    let pill = if vertical {
        div().w(px(38.)).h(px(3.))
    } else {
        div().w(px(3.)).h(px(38.))
    }
    .rounded(px(2.))
    .bg(ui.accent)
    .opacity(if dragging { 0.85 } else { 0. })
    .group_hover(HANDLE_GROUP, |s| s.opacity(0.8));

    let base = div()
        .id(SharedString::from(format!(
            "{}-board-split-{}",
            ctx.scope,
            if vertical { "v" } else { "h" }
        )))
        .group(HANDLE_GROUP)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .cursor(if vertical {
            CursorStyle::ResizeRow
        } else {
            CursorStyle::ResizeColumn
        })
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            on_start(BoardCommand::StartSplit { vertical }, window, cx);
        })
        .child(pill);

    if vertical {
        base.w_full().h(px(10.)).into_any_element()
    } else {
        base.h_full().w(px(10.)).into_any_element()
    }
}
