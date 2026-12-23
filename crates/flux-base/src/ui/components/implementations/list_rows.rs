//! The row of a list or a tree.

use gpui::prelude::*;
use gpui::{App, Div, ElementId, Stateful, div, px};

use crate::theme::UiColors;
use crate::ui::components::{RADIUS_SM, metrics};

/// A row of a list, as tall as the density says ([`metrics`]): a backdrop under the pointer; the
/// selected one on the soft accent, its text in the accent. The caller adds the icon, the label and
/// `on_click`.
pub fn list_row(id: impl Into<ElementId>, selected: bool, ui: UiColors, cx: &App) -> Stateful<Div> {
    let row = div()
        .id(id)
        .flex_none()
        .w_full()
        .h(px(metrics(cx).row))
        .px_2()
        .flex()
        .items_center()
        .gap_2()
        .overflow_hidden()
        .whitespace_nowrap()
        .rounded(px(RADIUS_SM))
        .cursor_pointer();
    if selected {
        row.bg(ui.accent_soft).text_color(ui.accent_text)
    } else {
        row.text_color(ui.text_soft)
            .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
            .active(move |style| style.bg(ui.pressed))
    }
}
