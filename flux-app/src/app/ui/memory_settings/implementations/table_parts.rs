use gpui::prelude::*;
use gpui::{Div, FontWeight, Hsla, IntoElement, SharedString, div, px};

use crate::app::ui::memory_settings::size_label;
use crate::base::components as ui;
use crate::base::theme::{self, UiColors};

/// The columns of numbers: fixed, so that a refresh moves nothing.
pub(in crate::app::ui::memory_settings) const VALUE_WIDTH: f32 = 76.;

pub(in crate::app::ui::memory_settings) const COUNT_WIDTH: f32 = 96.;

/// The bar of a part of the memory, as long as the part is of the whole.
pub(in crate::app::ui::memory_settings) const BAR_WIDTH: f32 = 140.;

/// The labels of the windows' and screens' rows.
pub(in crate::app::ui::memory_settings) const LABEL_WIDTH: f32 = 120.;

/// A number on top: its label, and the value large (`main`) or as the others; "—" until known.
pub(in crate::app::ui::memory_settings) fn tile(
    label: &'static str,
    bytes: Option<u64>,
    main: bool,
    ui: UiColors,
) -> Div {
    div()
        .flex_1()
        .min_w(px(140.))
        .flex()
        .flex_col()
        .gap_0p5()
        .px_3()
        .py_2()
        .child(
            div()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.dim)
                .child(label),
        )
        .child(
            div()
                .text_size(px(theme::TEXT_XL))
                .font_weight(if main {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if main { ui.foreground } else { ui.text_muted })
                .child(bytes.map_or_else(|| "—".to_string(), size_label)),
        )
}

/// A card's heading, with a summary on the right.
pub(in crate::app::ui::memory_settings) fn heading(
    title: &'static str,
    summary: Option<String>,
    ui: UiColors,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .pt_2()
        .pb_1()
        .child(div().flex_1().child(ui::section_label(title, ui)))
        .children(summary.map(|summary| {
            div()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.dim)
                .child(summary)
        }))
}

/// A row of a card: a label taking the room left, then fixed columns.
pub(in crate::app::ui::memory_settings) fn row(label: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .min_h(px(28.))
        .child(div().flex_1().min_w_0().truncate().child(label))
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
    let mut header = div()
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .text_size(px(theme::TEXT_XS))
        .text_color(ui.dim)
        .child(div().flex_1());
    for (title, width) in titles {
        header = header.child(value(*title, *width, ui.dim));
    }
    header
}

/// A quiet line in place of an empty table.
pub(in crate::app::ui::memory_settings) fn empty(text: &'static str, ui: UiColors) -> Div {
    div()
        .px_3()
        .pb_2()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.dim)
        .child(text)
}
