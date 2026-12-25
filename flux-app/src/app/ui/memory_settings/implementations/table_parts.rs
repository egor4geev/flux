use gpui::prelude::*;
use gpui::{Div, FontWeight, Hsla, IntoElement, SharedString, div, px, relative};

use crate::app::ui::memory_settings::size_label;
use crate::base::components as ui;
use crate::base::theme::{self, UiColors};

/// The columns of numbers: fixed, so that a refresh moves nothing.
pub(in crate::app::ui::memory_settings) const VALUE_WIDTH: f32 = 76.;

pub(in crate::app::ui::memory_settings) const COUNT_WIDTH: f32 = 96.;

/// Where the rows of an open part begin: under its name, past the arrow.
pub(in crate::app::ui::memory_settings) const INDENT: f32 = 35.;

/// The narrowest a number on top may be.
const TILE_WIDTH: f32 = 104.;

/// A number on top: large, in the accent color for the `main` one; its label under it; "—" until known.
pub(in crate::app::ui::memory_settings) fn tile(
    label: &'static str,
    bytes: Option<u64>,
    main: bool,
    ui: UiColors,
) -> Div {
    let color = if main { ui.accent_text } else { ui.foreground };
    div()
        .flex_1()
        .min_w(px(TILE_WIDTH))
        .flex()
        .flex_col()
        .gap(px(3.))
        .px(px(14.))
        .py(px(12.))
        .child(
            div()
                .whitespace_nowrap()
                .text_size(px(theme::TEXT_XL))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color)
                .child(bytes.map_or_else(|| "—".to_string(), size_label)),
        )
        .child(
            div()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.dim)
                .child(label),
        )
}

/// The rows of an open part.
pub(in crate::app::ui::memory_settings) fn rows() -> Div {
    div().w_full().flex().flex_col().pb_2()
}

/// A row of a part: a label taking the room left, then fixed columns.
pub(in crate::app::ui::memory_settings) fn row(label: impl IntoElement, ui: UiColors) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .gap_3()
        .pl(px(INDENT))
        .pr(px(16.))
        .py(px(3.))
        .min_h(px(28.))
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_soft)
        .child(div().flex_1().min_w_0().truncate().child(label))
}

/// A row with a bar as long as `bytes` are of the `largest`; the bar of the `rest` is quiet.
pub(in crate::app::ui::memory_settings) fn measured(
    label: impl IntoElement,
    bytes: u64,
    largest: u64,
    rest: bool,
    ui: UiColors,
) -> Div {
    let share = bytes as f32 / largest.max(1) as f32;
    let color = if rest { ui.dim } else { ui.accent };
    row(label, ui)
        .child(
            div()
                .flex_none()
                .w(relative(0.32))
                .child(ui::meter(share, color, ui)),
        )
        .child(value(size_label(bytes), VALUE_WIDTH, ui.foreground))
}

/// A number in a column of its own: the same width whatever the value.
pub(in crate::app::ui::memory_settings) fn value(
    text: impl Into<SharedString>,
    width: f32,
    color: Hsla,
) -> Div {
    div()
        .flex_none()
        .w(px(width))
        .flex()
        .justify_end()
        .whitespace_nowrap()
        .text_color(color)
        .child(text.into())
}

/// The columns' titles over a table's rows.
pub(in crate::app::ui::memory_settings) fn columns(
    titles: &[(&'static str, f32)],
    ui: UiColors,
) -> Div {
    let titles = titles
        .iter()
        .map(|(title, width)| value(*title, *width, ui.dim));
    row("", ui).text_size(px(theme::TEXT_XS)).children(titles)
}

/// A quiet line in place of an empty table.
pub(in crate::app::ui::memory_settings) fn empty(text: &'static str, ui: UiColors) -> Div {
    row(text, ui).text_color(ui.dim)
}

/// A quiet explanation under the rows.
pub(in crate::app::ui::memory_settings) fn remark(text: &'static str, ui: UiColors) -> Div {
    div()
        .w_full()
        .pl(px(INDENT))
        .pr(px(16.))
        .pt_1()
        .pb_1()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.dim)
        .child(text)
}
