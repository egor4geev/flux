//! Surfaces: islands, popovers, the modal backdrop, sheen, glow and shadows.

use gpui::prelude::*;
use gpui::{BoxShadow, Div, IntoElement, div, linear_color_stop, linear_gradient, point, px};

use crate::settings::UiStyle;
use crate::theme::{self, UiColors};
use crate::ui::components::{RADIUS_LG, RADIUS_XL};

/// Island: a standalone panel on the window's glass frame (tree, editor). The corner rounding
/// doesn't clip children: their backgrounds must keep away from the edge at the corners. In Flat
/// it is a plain panel: no rounding, border, shadow or sheen — the window's layout draws the lines
/// between panels (`Workspace::render`), and the theme's island color is opaque then.
pub fn island(ui: UiColors, style: UiStyle) -> Div {
    match style {
        UiStyle::Islands => div()
            .relative()
            .rounded(px(RADIUS_LG))
            .bg(ui.island)
            .border_1()
            .border_color(ui.island_border)
            .shadow(island_shadow(ui))
            .child(sheen(ui, RADIUS_LG)),
        UiStyle::Flat => div().relative().bg(ui.island),
    }
}

/// Popover: menus, pickers, project search, tooltips. Denser than an island and with a deep shadow:
/// it is above everything else.
pub fn popover(ui: UiColors) -> Div {
    div()
        .relative()
        .rounded(px(RADIUS_XL))
        .bg(ui.elevated)
        .border_1()
        .border_color(ui.elevated_border)
        .shadow(popover_shadow(ui))
        .font_family(theme::ui_font())
        .text_size(px(theme::TEXT_MD))
        .text_color(ui.foreground)
        .child(sheen(ui, RADIUS_XL))
}

/// The backdrop of a modal dialog: a light shade over the window that takes its clicks (the dialog
/// is modal, as in JetBrains IDEs). No blur and no animation: the dialog simply appears.
pub fn modal_backdrop(ui: UiColors) -> Div {
    div().occlude().bg(ui.backdrop)
}

/// A big window over the workspace (settings, a review of changes): a column on the popups' color.
/// The owner sizes it and lays it over [`window_backdrop`]. Rounding doesn't clip children: a
/// background inside keeps away from the corners or has the radius ([`RADIUS_XL`]) itself.
pub fn window(ui: UiColors) -> Div {
    div()
        .relative()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(RADIUS_XL))
        .bg(ui.elevated)
        .border_1()
        .border_color(ui.elevated_border)
        .shadow(window_shadow(ui))
        .font_family(theme::ui_font())
        .text_size(px(theme::TEXT_MD))
        .text_color(ui.foreground)
}

/// The shade under a [`window`]: the whole workspace, taking its clicks.
pub fn window_backdrop(ui: UiColors) -> Div {
    modal_backdrop(ui).absolute().inset_0()
}

/// Glass highlight: a light line along the top edge that fades out toward the corners. `inset` is
/// the offset from the side edges (the panel's corner radius).
pub fn sheen(ui: UiColors, inset: f32) -> impl IntoElement {
    let clear = UiColors::tint(ui.sheen, 0.);
    div()
        .absolute()
        .top_0()
        .left(px(inset))
        .right(px(inset))
        .h(px(1.))
        .flex()
        .child(div().flex_1().h_full().bg(linear_gradient(
            90.,
            linear_color_stop(clear, 0.),
            linear_color_stop(ui.sheen, 1.),
        )))
        .child(div().flex_1().h_full().bg(linear_gradient(
            90.,
            linear_color_stop(ui.sheen, 0.),
            linear_color_stop(clear, 1.),
        )))
}

/// Window frame background: a quiet tint of the accent from the top-left corner, gone before the
/// middle.
pub fn frame_glow(ui: UiColors) -> impl IntoElement {
    div().absolute().inset_0().bg(linear_gradient(
        135.,
        linear_color_stop(ui.frame_glow, 0.),
        linear_color_stop(UiColors::tint(ui.frame_glow, 0.), 0.4),
    ))
}

/// A shadow of the theme's color: `alpha` strong, `drop` px down, `blur` px soft.
fn shadow(ui: UiColors, alpha: f32, drop: f32, blur: f32) -> BoxShadow {
    BoxShadow {
        color: UiColors::tint(ui.shadow, alpha),
        offset: point(px(0.), px(drop)),
        blur_radius: px(blur),
        spread_radius: px(0.),
    }
}

/// Islands lie on the frame: a hint of a shadow.
pub fn island_shadow(ui: UiColors) -> Vec<BoxShadow> {
    vec![shadow(ui, 0.07, 1., 4.)]
}

/// The chosen segment lies on its control.
pub(in crate::ui::components) fn segment_shadow(ui: UiColors) -> Vec<BoxShadow> {
    vec![shadow(ui, 0.13, 1., 2.)]
}

/// Popups float.
pub fn popover_shadow(ui: UiColors) -> Vec<BoxShadow> {
    vec![shadow(ui, 0.13, 2., 9.), shadow(ui, 0.33, 15., 55.)]
}

fn window_shadow(ui: UiColors) -> Vec<BoxShadow> {
    vec![shadow(ui, 0.13, 2., 10.), shadow(ui, 0.27, 24., 80.)]
}
