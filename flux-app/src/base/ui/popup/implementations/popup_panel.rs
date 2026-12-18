//! The panel of a popup.

use gpui::prelude::*;
use gpui::{Div, div, px};

use crate::base::components::{self as ui, RADIUS_LG};
use crate::base::theme::{self, UiColors};

/// The popup surface: an elevated panel of the design system, as the context menu (a popover's
/// colors with the smaller radius of a compact list).
pub fn panel(ui: UiColors) -> Div {
    div()
        .relative()
        .rounded(px(RADIUS_LG))
        .bg(ui.elevated)
        .border_1()
        .border_color(ui.elevated_border)
        .shadow(ui::popover_shadow(ui))
        .font_family(theme::UI_FONT)
        .text_size(px(theme::TEXT_MD))
        .text_color(ui.foreground)
        .child(ui::sheen(ui, RADIUS_LG))
}
