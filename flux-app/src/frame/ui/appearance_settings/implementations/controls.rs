use gpui::prelude::*;
use gpui::{App, Div, FontWeight, SharedString, Stateful, Window, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::frame::settings_view::{self, Section};
use crate::workspace::Workspace;

/// The plugin's name in the interface language, from the window's plugins.
pub(in crate::frame::ui::appearance_settings) fn plugin_name(
    id: &str,
    window: &Window,
    cx: &App,
) -> Option<String> {
    let workspace = window.root::<Workspace>().flatten()?;
    let plugins = workspace.read(cx).plugins.read(cx);
    plugins.plugin(id).map(|plugin| plugin.name().to_string())
}

/// The page's title and what it is about, as the other pages of Settings have.
pub(in crate::frame::ui::appearance_settings) fn header(
    title: &'static str,
    description: &'static str,
    ui: UiColors,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(px(theme::TEXT_LG))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(div().text_color(ui.text_muted).child(description))
}

/// A row with a switch, as Do Not Disturb in Settings → Notifications.
pub(in crate::frame::ui::appearance_settings) fn switch_row(
    id: &'static str,
    title: &'static str,
    detail: &'static str,
    on: bool,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_3()
        .p_3()
        .rounded(px(ui::RADIUS_MD))
        .border_1()
        .border_color(ui.island_border)
        .cursor_pointer()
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

/// A link to Settings → Plugins, which opens on the Marketplace.
pub(in crate::frame::ui::appearance_settings) fn marketplace_link(
    id: &'static str,
    label: &'static str,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .gap_1p5()
        .text_color(ui.accent_text)
        .cursor_pointer()
        .hover(|style| style.underline())
        .on_click(|_, window, cx| open_plugins(window, cx))
        .child(icon(IconName::Puzzle, ui.accent_text).size(px(14.)))
        .child(label)
}

/// Settings open on Plugins (the Marketplace is its first tab) instead of Appearance.
fn open_plugins(window: &mut Window, cx: &mut App) {
    let Some(workspace) = window.root::<Workspace>().flatten() else {
        return;
    };
    window.defer(cx, move |window, cx| {
        workspace.update(cx, |workspace, cx| {
            settings_view::open(workspace, Section::Plugins, window, cx)
        });
    });
}
