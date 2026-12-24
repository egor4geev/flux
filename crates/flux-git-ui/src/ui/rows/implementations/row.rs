//! The frame of a row: its height, the backdrop of the selection and of the mouse.

use gpui::prelude::*;
use gpui::{App, Div, ElementId, Stateful, div, px};

use crate::ui::rows::RowLook;
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::theme::UiColors;

/// A little lower than the rows of the project's tree: there are more of them, and they are read as a table.
const LOWER: f32 = 2.;

const LEAST: f32 = 23.;

/// The size of a row's name.
const TEXT: f32 = 12.5;

/// The height of a row, by the density chosen in Settings; a virtual list needs it for its rows.
pub(crate) fn row_height(cx: &App) -> f32 {
    (ui::metrics(cx).row - LOWER).max(LEAST)
}

/// An empty row for [`file`](super::file_rows::file), [`group`](super::group_rows::group) or
/// [`commit`](super::commit_rows::commit) to fill; the caller adds the clicks.
pub(crate) fn row(
    id: impl Into<ElementId>,
    look: RowLook,
    ui: UiColors,
    cx: &App,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .w_full()
        .h(px(row_height(cx)))
        .px_2()
        .flex()
        .items_center()
        .gap(px(7.))
        .overflow_hidden()
        .whitespace_nowrap()
        .rounded(px(RADIUS_SM))
        .text_size(px(TEXT))
        .text_color(ui.foreground)
        // The border is always there, so that a row chosen doesn't move its text.
        .border_1()
        .border_color(gpui::transparent_black())
        .map(|row| match (look.selected, look.focused) {
            (false, _) => row.hover(move |style| style.bg(ui.hover)),
            (true, false) => row.bg(ui.list_selected_inactive),
            (true, true) => row
                .bg(ui.list_selected)
                .border_color(UiColors::tint(ui.accent, 0.45)),
        })
}
