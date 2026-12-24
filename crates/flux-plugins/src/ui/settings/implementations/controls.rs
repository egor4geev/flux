use flux_plugin::api::ui::Tone;
use gpui::{AnyElement, SharedString};

use crate::base::components as ui;
use crate::base::theme::UiColors;

/// The color of a status line's tone, as in the plugins' tool windows.
pub(in crate::ui::settings) fn tone_color(tone: Tone, ui: UiColors) -> gpui::Hsla {
    match tone {
        Tone::Normal => ui.foreground,
        Tone::Muted => ui.text_muted,
        Tone::Dim => ui.dim,
        Tone::Accent => ui.accent_text,
        Tone::Success => ui.success,
        Tone::Warning => ui.warning,
        Tone::Error => ui.error,
    }
}

/// A pulsing dot: the plugin works ("Checking…"). With the animations off, a still one.
pub(in crate::ui::settings) fn busy_dot(key: &str, ui: UiColors) -> AnyElement {
    ui::pulse_dot(
        SharedString::from(format!("plugin-setting-busy-{key}")),
        8.,
        ui.accent,
    )
}
