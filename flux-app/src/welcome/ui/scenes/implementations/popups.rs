use gpui::prelude::*;
use gpui::{App, BoxShadow, Div, div, point, px};

use crate::base::components as ui;
use crate::base::theme::{Theme, UiColors};
use crate::welcome::ui::scenes::opaque;

/// A popup of the small window — a list at the caret, a search, a hover: the elevated surface
/// with its border and shadow.
pub fn popup(cx: &App) -> Div {
    let ui = Theme::ui(cx);
    div()
        .rounded(px(10.))
        .bg(opaque(ui.elevated))
        .border_1()
        .border_color(ui.elevated_border)
        .shadow(ui::popover_shadow(ui))
        .text_color(ui.foreground)
}

/// The focus ring of a field.
pub(in crate::welcome::ui::scenes) fn ring(ui: UiColors) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: ui.focus_ring,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(2.),
    }]
}
