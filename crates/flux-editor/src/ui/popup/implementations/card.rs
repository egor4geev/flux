//! The card of a list at the caret: its surface, a row, a line of small print.

use gpui::prelude::*;
use gpui::{Div, ElementId, Stateful, div, px};

use flux_base::components::RADIUS_SM;
use flux_base::popup;
use flux_base::theme::{self, UiColors};

/// Height of a row.
pub(in crate::ui) const ROW_HEIGHT: f32 = 27.;

/// Inset of the rows from the card's edge, and of a row's content from the row's edge.
pub(in crate::ui) const CARD_PADDING: f32 = 5.;

pub(in crate::ui) const ROW_PADDING: f32 = 8.;

/// The card itself, over whatever is under it.
pub(in crate::ui) fn card(ui: UiColors) -> Div {
    popup::panel(ui)
        .occlude()
        .p(px(CARD_PADDING))
        .flex()
        .flex_col()
}

/// A row: the selected one is tinted, another lights up under the mouse. Its content and its
/// click are the caller's.
pub(in crate::ui) fn row(id: impl Into<ElementId>, selected: bool, ui: UiColors) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .w_full()
        .h(px(ROW_HEIGHT))
        .px(px(ROW_PADDING))
        .flex()
        .items_center()
        .gap_2()
        .overflow_hidden()
        .whitespace_nowrap()
        .rounded(px(RADIUS_SM))
        .cursor_pointer()
        .when(selected, |row| row.bg(ui.list_selected))
        .when(!selected, |row| row.hover(|style| style.bg(ui.hover)))
}

/// A line of small print: a count under the list, why the list is empty, what a form's field
/// means.
pub(in crate::ui) fn note(ui: UiColors) -> Div {
    div()
        .flex_none()
        .px(px(9.))
        .pt(px(6.))
        .pb(px(3.))
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
}
