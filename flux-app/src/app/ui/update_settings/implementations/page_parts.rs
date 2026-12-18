use flux_update::Channel;
use gpui::prelude::*;
use gpui::{App, Div, SharedString, Window, div, px};

use crate::base::components as ui;
use crate::base::theme::{self, UiColors};
use crate::i18n::tr;

/// The release notes in place of the Settings (one dialog at a time).
pub(in crate::app::ui::update_settings) fn show_notes(
    manifest: flux_update::Manifest,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(handle) = window
        .window_handle()
        .downcast::<crate::workspace::Workspace>()
    else {
        return;
    };
    cx.defer(move |cx| {
        handle
            .update(cx, |workspace, window, cx| {
                crate::app::update_notes::open(workspace, manifest, window, cx)
            })
            .ok();
    });
}

pub fn channel_label(channel: Channel) -> &'static str {
    match channel {
        Channel::Stable => tr("Stable"),
        Channel::Beta => tr("Beta"),
    }
}

pub fn channel_color(channel: Channel, ui: UiColors) -> gpui::Hsla {
    match channel {
        Channel::Stable => ui.success,
        Channel::Beta => ui.warning,
    }
}

/// A row with a title, a line of detail under it, and a switch on the right (Updates, Memory).
pub(crate) fn switch_row(
    id: &'static str,
    title: &'static str,
    detail: &'static str,
    on: bool,
    ui: UiColors,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .py_2()
        .rounded(px(ui::RADIUS_MD))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(title)
                .child(
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(detail),
                ),
        )
        .child(ui::switch(
            SharedString::from(format!("{id}-switch")),
            on,
            ui,
        ))
}

/// A group of rows in a quiet border (Updates, Memory).
pub(crate) fn card(ui: UiColors) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_0p5()
        .p_1()
        .rounded(px(ui::RADIUS_MD))
        .border_1()
        .border_color(ui.island_border)
}
