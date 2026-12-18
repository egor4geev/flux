use gpui::App;

use crate::base::components as ui;
use crate::base::settings::UiStyle;
use crate::base::theme::UiColors;
use crate::workspace::islands::IslandLook;

impl IslandLook {
    pub(in crate::workspace) fn new(ui: UiColors, cx: &App) -> Self {
        let style = ui::style(cx);
        let flat = style == UiStyle::Flat;
        Self {
            ui,
            style,
            flat,
            gap: ui::island_gap(style),
            line: ui.island_border,
            border: if flat { 1. } else { 2. },
        }
    }
}
