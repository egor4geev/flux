//! The tabs' faces and the resize handle of the window.

use gpui::prelude::*;
use gpui::{CursorStyle, FontWeight, SharedString, div, px};

use crate::base::components::{GAP, RADIUS_LG};
use crate::base::icons::{IconName, icon};
use crate::base::tab_strip;
use crate::base::theme::UiColors;
use crate::git::ui::window::DraggedEdge;

const RESIZE_GROUP: &str = "git-window-resize";

const RESIZE_HANDLE_HEIGHT: f32 = GAP;

/// How a tab looks as a ghost when it closes (`crate::base::tab_strip::Face`): its icon and title, in
/// the place of the tab's own.
pub(in crate::git::ui::window) fn tab_face(
    title: SharedString,
    is_log: bool,
    active: bool,
    ui: UiColors,
) -> tab_strip::Face {
    std::rc::Rc::new(move || {
        let glyph = if is_log {
            IconName::Commit
        } else {
            IconName::History
        };
        div()
            .size_full()
            .pl_2()
            .flex()
            .items_center()
            .gap_1p5()
            .border_1()
            .border_color(gpui::transparent_black())
            .text_color(if active { ui.foreground } else { ui.text_muted })
            .when(active, |face| face.font_weight(FontWeight::MEDIUM))
            .child(icon(glyph, ui.accent).size(px(13.)))
            .child(div().whitespace_nowrap().child(title.clone()))
            .into_any_element()
    })
}

/// Its middle is `center` past the edge (`ui::resize_handle_center`): in the gap between islands,
/// or on the line between Flat panels (part 10.4).
pub(in crate::git::ui::window) fn resize_handle(
    resizing: bool,
    center: f32,
    ui: UiColors,
) -> impl IntoElement {
    div()
        .id("git-window-resize")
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
