use gpui::prelude::*;
use gpui::{AnyElement, App, Div, Hsla, SharedString, div, px, svg};

use crate::PluginStatus;
use crate::base::icons::{self, IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf};
use crate::model::manager::{Shown, unavailable_reason};
use crate::ui::manager::parts::{face, state};
use crate::ui::manager::theme_face;

/// What a plugin is doing, as its row says it.
pub(in crate::ui::manager) fn status_line(plugin: &Shown, ui: UiColors) -> Div {
    match &plugin.status {
        PluginStatus::Running => state(tr("Running"), Some(ui.success), ui.success),
        PluginStatus::Starting => state(tr("Starting…"), Some(ui.accent), ui.accent_text),
        PluginStatus::Stopped { error, .. } => {
            state(trf("Stopped: {0}", &[error]), Some(ui.error), ui.error)
        }
        PluginStatus::Unavailable(reason) => state(
            unavailable_reason(&plugin.entry, reason),
            Some(ui.warning),
            ui.warning,
        ),
        PluginStatus::Disabled => state(tr("Disabled"), None, ui.text_muted),
    }
}

/// The plugin's tile: its themes' colors, or its icon from the manifest (a monochrome SVG of its
/// folder), or a puzzle piece.
pub(in crate::ui::manager) fn plugin_face(plugin: &Shown, size: f32, cx: &App) -> Div {
    if let Some(tile) = theme_face(&plugin.id, size, cx) {
        return tile;
    }
    let ui = Theme::ui(cx);
    let color = if plugin.on() { ui.accent_text } else { ui.dim };
    let glyph = px(size * 0.53);
    let glyph = match &plugin.manifest().icon {
        Some(file) => svg()
            .path(icons::plugin_asset(&plugin.id, file))
            .flex_none()
            .size(glyph)
            .text_color(color)
            .into_any_element(),
        None => icon(IconName::Puzzle, color)
            .flex_none()
            .size(glyph)
            .into_any_element(),
    };
    face(glyph, size, ui)
}

pub(crate) fn code_text(text: impl Into<SharedString>, ui: UiColors) -> AnyElement {
    div()
        .font_family(theme::code_font())
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.foreground)
        .child(text.into())
        .into_any_element()
}

/// A row of the Permissions tab: the icon and the text, in the warning tone for a broad
/// permission. A long list of hosts wraps.
pub(in crate::ui::manager) fn permission_row(
    name: IconName,
    color: Hsla,
    text: SharedString,
    text_color: Hsla,
) -> AnyElement {
    div()
        .flex()
        .items_start()
        .gap(px(10.))
        .py(px(7.))
        .child(
            div()
                .flex_none()
                .pt(px(2.))
                .child(icon(name, color).size(px(14.))),
        )
        .child(div().flex_1().min_w_0().text_color(text_color).child(text))
        .into_any_element()
}

/// Facts of a plugin: a label and a value a row (the Overview of the Installed and of the
/// Marketplace).
pub(crate) fn facts_view(facts: Vec<(&'static str, AnyElement)>, ui: UiColors) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .text_size(px(12.5))
        .children(facts.into_iter().map(|(label, value)| {
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex_none()
                        .w(px(130.))
                        .text_color(ui.text_muted)
                        .child(label),
                )
                .child(div().flex_1().min_w_0().child(value))
        }))
}
