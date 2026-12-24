//! The window's style (glass or flat), the gaps between islands, the resize handles.

use gpui::prelude::*;
use gpui::{
    App, CursorStyle, IntoElement, MouseButton, MouseDownEvent, Window, WindowBackgroundAppearance,
    div, px,
};

use crate::settings::{self, UiStyle};
use crate::theme::{self, UiColors};
use crate::ui::components::{DraggedBottomIslandEdge, DraggedLeftIslandEdge, GAP, RADIUS_LG};

// --- The look of the window (Settings → Appearance → Interface, part 10.4) ---

/// The look of the window: Islands on glass, or Flat panels edge to edge.
pub fn style(cx: &App) -> UiStyle {
    settings::ui_style(cx)
}

/// Chooses the look of the window (the Interface page, Quick Switch): saved and applied at once to
/// every window — the theme's surfaces turn opaque or glass again ([`theme::apply`]), the windows'
/// backgrounds follow.
pub fn set_style(style: UiStyle, cx: &mut App) {
    if settings::ui_style(cx) == style {
        return;
    }
    settings::update_appearance(cx, |appearance| appearance.ui_style = style);
    theme::apply(cx);
    // After the event that chose it: the window it came from is being updated until then, and an
    // update of it now would be refused.
    cx.defer(|cx| {
        for window in cx.windows() {
            window
                .update(cx, |_, window, cx| apply_window_style(window, cx))
                .ok();
        }
    });
    cx.refresh_windows();
}

/// Applies the look of the window to a window Flux is opening, or to every window when the look
/// changes: the blurred desktop behind the glass of Islands, an opaque window for Flat.
pub fn apply_window_style(window: &mut Window, cx: &App) {
    window.set_background_appearance(match style(cx) {
        UiStyle::Islands => WindowBackgroundAppearance::Blurred,
        UiStyle::Flat => WindowBackgroundAppearance::Opaque,
    });
}

/// The gap between islands and from the islands to the window's edges: none in Flat, where the
/// panels meet at a line.
pub fn island_gap(style: UiStyle) -> f32 {
    match style {
        UiStyle::Islands => GAP,
        UiStyle::Flat => 0.,
    }
}

/// The thickness of the handle on an island's edge that resizes it (an accent line on hover).
pub const RESIZE_HANDLE: f32 = GAP;

/// How far from the edge of a panel's content the middle of its resize handle is: in the gap
/// between islands (past the island's 1 px border), or on the 1 px line between Flat panels. The
/// handle sits `resize_handle_center + RESIZE_HANDLE / 2` out; dragging puts the edge where the
/// middle of the handle is under the mouse, so the edge doesn't jump.
pub fn resize_handle_center(style: UiStyle) -> f32 {
    match style {
        UiStyle::Islands => 1. + RESIZE_HANDLE / 2.,
        UiStyle::Flat => 0.5,
    }
}

/// A press on a resize handle leaves the keyboard where it was: without it the window's root, which
/// takes the clicks nobody claimed, would take it from the panel being resized.
pub fn keep_focus(_: &MouseDownEvent, window: &mut Window, _: &mut App) {
    window.prevent_default();
}

/// The right edge of a left-island tool, with a resize cursor and an accent line while hovered
/// or dragged.
pub fn left_island_resize_handle(
    id: &'static str,
    resizing: bool,
    center: f32,
    ui: UiColors,
) -> impl IntoElement {
    div()
        .id(id)
        .group(id)
        .absolute()
        .top_0()
        .bottom_0()
        .right(px(-(center + RESIZE_HANDLE / 2.)))
        .w(px(RESIZE_HANDLE))
        .py(px(RADIUS_LG))
        .flex()
        .justify_center()
        .cursor(CursorStyle::ResizeLeftRight)
        .on_mouse_down(MouseButton::Left, keep_focus)
        .on_drag(DraggedLeftIslandEdge, |_, _, _, cx| {
            cx.new(|_| DraggedLeftIslandEdge)
        })
        .child(
            div()
                .id("resize-line")
                .w(px(2.))
                .h_full()
                .rounded(px(1.))
                .bg(ui.focus_border)
                .when(!resizing, |line| {
                    line.opacity(0.).group_hover(id, |style| style.opacity(1.))
                }),
        )
}

/// The top edge of a tool under the editor: a resize cursor and an accent line while hovered or
/// dragged.
pub fn bottom_island_resize_handle(
    id: &'static str,
    resizing: bool,
    center: f32,
    ui: UiColors,
) -> impl IntoElement {
    div()
        .id(id)
        .group(id)
        .absolute()
        .top(px(-(center + RESIZE_HANDLE / 2.)))
        .left_0()
        .right_0()
        .h(px(RESIZE_HANDLE))
        .px(px(RADIUS_LG))
        .flex()
        .items_center()
        .cursor(CursorStyle::ResizeUpDown)
        .on_mouse_down(MouseButton::Left, keep_focus)
        .on_drag(DraggedBottomIslandEdge, |_, _, _, cx| {
            cx.new(|_| DraggedBottomIslandEdge)
        })
        .child(
            div()
                .id("resize-line")
                .w_full()
                .h(px(2.))
                .rounded(px(1.))
                .bg(ui.focus_border)
                .when(!resizing, |line| {
                    line.opacity(0.).group_hover(id, |style| style.opacity(1.))
                }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Islands keep their resize handles in the gap, as before part 10.4 (1 px border + the gap,
    /// the edge under the middle); Flat panels have no gap, and the handle straddles their line.
    #[test]
    fn resize_handles_sit_in_the_gap_or_on_the_line() {
        assert_eq!(island_gap(UiStyle::Islands), GAP);
        assert_eq!(island_gap(UiStyle::Flat), 0.);
        let islands = resize_handle_center(UiStyle::Islands);
        assert_eq!(islands, 1. + GAP / 2.);
        assert_eq!(islands + RESIZE_HANDLE / 2., 1. + GAP);
        let flat = resize_handle_center(UiStyle::Flat);
        assert!(flat - RESIZE_HANDLE / 2. < 0. && flat + RESIZE_HANDLE / 2. > 1.);
    }
}
