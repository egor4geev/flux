use flux_plugin::registry::{PluginSource, ScanError};
use gpui::prelude::*;
use gpui::{SharedString, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::i18n::tr;
use crate::plugins::PluginStatus;

pub(in crate::plugins::ui::manager) fn is_on(status: &PluginStatus) -> bool {
    matches!(
        status,
        PluginStatus::Running | PluginStatus::Starting | PluginStatus::Stopped { .. }
    )
}

/// A folder that looks like a plugin but can't be read: its name, why, the full path on hover.
pub(in crate::plugins::ui::manager) fn broken_row(
    index: usize,
    error: ScanError,
    ui: UiColors,
) -> impl IntoElement {
    let name = error
        .path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| error.path.to_string_lossy().into_owned());
    let path: SharedString = error.path.to_string_lossy().into_owned().into();
    div()
        .id(("broken-plugin", index))
        .px_2()
        .py_1p5()
        .flex()
        .gap_2()
        .rounded(px(ui::RADIUS_SM))
        .tooltip(ui::tooltip(path, None))
        .child(icon(IconName::Error, ui.error).size(px(14.)).mt_0p5())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().truncate().text_color(ui.foreground).child(name))
                .child(
                    div()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.error)
                        .child(error.message),
                ),
        )
}

pub(in crate::plugins::ui::manager) fn group_label(source: PluginSource) -> &'static str {
    match source {
        PluginSource::Dev => tr("Development"),
        PluginSource::Installed => tr("Downloaded"),
        PluginSource::Bundled => tr("Bundled"),
    }
}
