//! What the rows are put in: the column of a page, a card.

use gpui::prelude::*;
use gpui::{Div, div, px};

use crate::components as ui;
use crate::theme::UiColors;
use crate::ui::params::{Corners, Item};

/// The distance between the sections of a page.
const SECTION_GAP: f32 = 26.;

/// A page: its sections one under another.
pub fn column() -> Div {
    div().w_full().flex().flex_col().gap(px(SECTION_GAP))
}

/// Rows in a frame, a line between them.
pub fn card(rows: impl IntoIterator<Item = impl Into<Item>>, ui: UiColors) -> Div {
    let rows: Vec<Item> = rows.into_iter().map(Into::into).collect();
    let last = rows.len().saturating_sub(1);
    let rows = rows.into_iter().enumerate().map(|(index, row)| {
        let corners = Corners {
            top: index == 0,
            bottom: index == last,
        };
        div()
            .w_full()
            .when(index > 0, |row| row.border_t_1().border_color(ui.divider))
            .child(row.cornered(corners))
    });
    div()
        .w_full()
        .flex()
        .flex_col()
        .rounded(px(ui::RADIUS_MD))
        .bg(ui.island)
        .border_1()
        .border_color(ui.island_border)
        .children(rows)
}
