use gpui::App;

use crate::base::components as ui;
use crate::base::settings::UiStyle;

/// The gap between the small window's islands: none in Flat, where panels meet at a line.
pub(in crate::welcome::ui::scenes_vcs) fn gap(cx: &App) -> f32 {
    if ui::style(cx) == UiStyle::Flat {
        0.
    } else {
        6.
    }
}

pub(in crate::welcome::ui::scenes_vcs) fn flat(cx: &App) -> bool {
    ui::style(cx) == UiStyle::Flat
}
