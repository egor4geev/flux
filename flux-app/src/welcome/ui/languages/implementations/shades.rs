use gpui::Hsla;

use crate::base::theme::UiColors;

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
