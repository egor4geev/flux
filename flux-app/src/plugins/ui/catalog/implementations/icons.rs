use crate::base::icons::{IconName, icon};
use crate::plugins::model::catalog::index_icon;
use flux_plugin::catalog::IndexEntry;
use gpui::prelude::*;
use gpui::{AnyElement, Hsla, px, svg};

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
