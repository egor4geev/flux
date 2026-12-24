use flux_plugin::registry::ScanError;
use gpui::prelude::*;
use gpui::{SharedString, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::UiColors;
use crate::ui::manager::parts::{FACE, face, row, state};

/// A folder that looks like a plugin but can't be read: its name, why, the full path on hover.
pub(in crate::ui::manager) fn broken_row(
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
    let glyph = icon(IconName::Warning, ui.warning)
        .size(px(17.))
        .into_any_element();
    row(
        format!("broken-plugin-{index}"),
        false,
        face(glyph, FACE, ui),
        name,
        state(error.message.clone(), None, ui.error),
        None,
        ui,
    )
    .cursor_default()
    .tooltip(ui::tooltip(
        SharedString::from(format!("{path}\n{}", error.message)),
        None,
    ))
}
