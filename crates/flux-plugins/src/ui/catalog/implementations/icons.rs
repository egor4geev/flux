use crate::base::icons::{IconName, icon};
use crate::model::catalog::index_icon;
use flux_plugin::catalog::IndexEntry;
use gpui::prelude::*;
use gpui::{AnyElement, App, Div, Hsla, px, svg};

use crate::base::theme::Theme;
use crate::ui::manager::parts::face;
use crate::ui::manager::theme_face;

/// The plugin's icon of the index in `color`, or a puzzle piece.
pub fn entry_icon(entry: &IndexEntry, size: f32, color: Hsla) -> AnyElement {
    match index_icon(entry) {
        Some(path) => svg()
            .path(path)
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

/// The plugin's tile: the colors of its themes once they are installed, else its icon.
pub(in crate::ui::catalog) fn entry_face(entry: &IndexEntry, size: f32, cx: &App) -> Div {
    let ui = Theme::ui(cx);
    theme_face(&entry.id, size, cx)
        .unwrap_or_else(|| face(entry_icon(entry, size * 0.53, ui.accent_text), size, ui))
}
