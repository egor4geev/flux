use gpui::prelude::*;
use gpui::{AnyElement, Div, Hsla, SharedString, div, px, svg};

use crate::base::components as ui;
use crate::base::icons::{self, IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::i18n::{tr, trf};
use crate::plugins::PluginStatus;
use crate::plugins::model::manager::{Shown, unavailable_reason};

/// What a plugin is doing, as its row says it, and the color.
pub(in crate::plugins::ui::manager) fn status_line(
    plugin: &Shown,
    ui: UiColors,
) -> (SharedString, Hsla) {
    match &plugin.status {
        PluginStatus::Running => (tr("Running").into(), ui.dim),
        PluginStatus::Starting => (tr("Starting…").into(), ui.accent_text),
        PluginStatus::Stopped { error, .. } => (trf("Stopped: {0}", &[error]).into(), ui.error),
        PluginStatus::Unavailable(reason) => {
            (unavailable_reason(&plugin.entry, reason).into(), ui.warning)
        }
        PluginStatus::Disabled => (tr("Disabled").into(), ui.dim),
    }
}

/// The plugin's icon from its manifest (a monochrome SVG of its folder), or a puzzle piece.
pub(in crate::plugins::ui::manager) fn plugin_icon(
    plugin: &Shown,
    size: f32,
    color: Hsla,
) -> AnyElement {
    match &plugin.manifest().icon {
        Some(file) => svg()
            .path(icons::plugin_asset(&plugin.id, file))
            .flex_none()
            .size(px(size))
            .text_color(color)
            .into_any_element(),
        None => icon(IconName::Puzzle, color)
            .flex_none()
            .size(px(size))
            .into_any_element(),
    }
}

/// Elements with a dot between them: "Egor Ageev · github.com/…".
pub(crate) fn dot_separated(items: Vec<AnyElement>, ui: UiColors) -> Vec<AnyElement> {
    let mut joined = Vec::new();
    for (index, item) in items.into_iter().enumerate() {
        if index > 0 {
            joined.push(
                div()
                    .flex_none()
                    .text_color(ui.dim)
                    .child("·")
                    .into_any_element(),
            );
        }
        joined.push(item);
    }
    joined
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
pub(in crate::plugins::ui::manager) fn permission_row(
    name: IconName,
    color: Hsla,
    text: SharedString,
    text_color: Hsla,
    ui: UiColors,
) -> AnyElement {
    div()
        .flex()
        .items_start()
        .gap_2p5()
        .px_2()
        .py_1p5()
        .rounded(px(ui::RADIUS_SM))
        .bg(ui.input_background)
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
        .gap_2()
        .children(facts.into_iter().map(|(label, value)| {
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex_none()
                        .w(px(110.))
                        .text_color(ui.dim)
                        .child(label),
                )
                .child(div().flex_1().min_w_0().child(value))
        }))
}
