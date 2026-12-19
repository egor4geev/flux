use gpui::prelude::*;
use gpui::{AnyElement, Div, Hsla, div, px};

use crate::base::theme::UiColors;

/// A language's icon on a square of its shade.
pub(in crate::welcome::ui::languages) fn icon_tile(icon: AnyElement, shade: Hsla) -> Div {
    div()
        .flex_none()
        .size(px(30.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .bg(UiColors::tint(shade, 0.14))
        .child(icon)
}

/// The shade a language plugin names for its icon (`icon-color`), in the theme's colors.
pub(in crate::welcome::ui::languages) fn shade(name: Option<&str>, ui: UiColors) -> Hsla {
    match name.map(|name| name.replace('_', "-")).as_deref() {
        Some("blue") => ui.blue,
        Some("indigo") => ui.indigo,
        Some("violet") => ui.violet,
        Some("pink") => ui.pink,
        Some("red") => ui.red,
        Some("orange") => ui.orange,
        Some("amber") => ui.amber,
        Some("lime") => ui.lime,
        Some("green") => ui.green,
        Some("teal") => ui.teal,
        Some("cyan") => ui.cyan,
        Some(hex) if hex.starts_with('#') => u32::from_str_radix(&hex[1..], 16)
            .ok()
            .filter(|_| hex.len() == 7)
            .map_or(ui.text_muted, |value| gpui::rgb(value).into()),
        _ => ui.text_muted,
    }
}
