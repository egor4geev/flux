//! Registering the page, changing a setting, a row with a switch.

use gpui::prelude::*;
use gpui::{App, Div, SharedString, div, px};

use crate::base::components as ui;
use crate::base::settings::{self, EditorSettings};
use crate::base::theme::{self, UiColors};

pub fn init(_cx: &mut App) {}

/// The additional indents offered, in spaces.
pub(in crate::editor::ui::settings_page) const EXTRA_INDENTS: [u32; 4] = [0, 2, 4, 8];

/// Changes the editor settings, saves them, and redraws the windows: their editors wrap as the
/// settings say now.
pub(in crate::editor::ui::settings_page) fn change(
    cx: &mut App,
    change: impl FnOnce(&mut EditorSettings),
) {
    settings::update_editor(cx, change);
    cx.refresh_windows();
}

/// A row with a title, a line of detail under it, and a switch on the right; a click anywhere on
/// it switches.
pub(in crate::editor::ui::settings_page) fn switch_row(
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
