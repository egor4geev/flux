use gpui::prelude::*;
use gpui::{Div, Hsla, MouseButton, div, px};

use crate::base::components::{self as ui, RADIUS_XL};
use crate::base::settings::UiStyle;
use crate::base::theme::UiColors;

/// Wraps a panel with Islands floating glass styling OR Flat flush opaque styling, blocking canvas
/// pan/scroll events from leaking through the overlay.
pub(in crate::flows::ui) fn overlay_panel(style: UiStyle, ui: UiColors) -> Div {
    let base = div()
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation());
    match style {
        UiStyle::Islands => base
            .rounded(px(RADIUS_XL))
            .bg(Hsla {
                a: 0.94,
                ..ui.elevated
            })
            .border_1()
            .border_color(ui.elevated_border)
            .shadow(ui::popover_shadow(ui))
            .child(ui::sheen(ui, RADIUS_XL)),
        UiStyle::Flat => base.bg(ui.island),
    }
}

/// Compact floating pill/HUD/dock chrome over the canvas (stays slightly elevated in both styles).
pub(in crate::flows::ui) fn floating_bar(style: UiStyle, ui: UiColors) -> Div {
    let base = div()
        .occlude()
        .rounded(px(12.))
        .border_1()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation());
    match style {
        UiStyle::Islands => base
            .bg(Hsla {
                a: 0.94,
                ..ui.elevated
            })
            .border_color(ui.elevated_border)
            .shadow(ui::popover_shadow(ui)),
        UiStyle::Flat => base
            .bg(ui.elevated)
            .border_color(ui.island_border)
            .shadow(ui::island_shadow(ui)),
    }
}
