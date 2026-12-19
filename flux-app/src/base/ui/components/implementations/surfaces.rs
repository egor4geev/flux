//! Surfaces: islands, popovers, the modal backdrop, sheen, glow and shadows.

use gpui::prelude::*;
use gpui::{BoxShadow, Div, IntoElement, div, linear_color_stop, linear_gradient, point, px};

use crate::base::settings::UiStyle;
use crate::base::theme::{self, UiColors};
use crate::base::ui::components::{RADIUS_LG, RADIUS_XL};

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
        .font_family(theme::UI_FONT)
        .text_size(px(theme::TEXT_MD))
        .text_color(ui.foreground)
        .child(sheen(ui, RADIUS_XL))
}

/// The backdrop of a modal dialog: a light shade over the window that takes its clicks (the dialog
/// is modal, as in JetBrains IDEs). No blur and no animation: the dialog simply appears.
pub fn modal_backdrop(ui: UiColors) -> Div {
    div().occlude().bg(UiColors::tint(ui.shadow, 0.18))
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

/// Window frame background: glass tint and a colored glow from the top-left corner.
pub fn frame_glow(ui: UiColors) -> impl IntoElement {
    div().absolute().inset_0().bg(linear_gradient(
        135.,
        linear_color_stop(ui.frame_glow, 0.),
        linear_color_stop(UiColors::tint(ui.frame_glow, 0.), 0.55),
    ))
}

pub fn island_shadow(ui: UiColors) -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: UiColors::tint(ui.shadow, 0.25),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
        },
        BoxShadow {
            color: UiColors::tint(ui.shadow, 0.22),
            offset: point(px(0.), px(8.)),
            blur_radius: px(24.),
            spread_radius: px(-6.),
        },
    ]
}

pub fn popover_shadow(ui: UiColors) -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: UiColors::tint(ui.shadow, 0.35),
            offset: point(px(0.), px(2.)),
            blur_radius: px(6.),
            spread_radius: px(0.),
        },
        BoxShadow {
            color: ui.shadow,
            offset: point(px(0.), px(18.)),
            blur_radius: px(48.),
            spread_radius: px(-8.),
        },
    ]
}
