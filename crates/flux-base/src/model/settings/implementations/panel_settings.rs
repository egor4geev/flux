//! The settings of release 0.10.0: the landscapes, the panels, the strips and the status bar, the
//! density of rows and the size of icons.

use gpui::App;

use crate::model::settings::{
    Density, LandscapeSettings, PanelsSettings, Settings, claude, memory_in_status_bar, save,
};

/// The size of the strips' icons, in pixels: the default and the limits.
pub const ICON_SIZE: f32 = 16.;

pub const ICON_SIZES: std::ops::RangeInclusive<f32> = 12. ..=22.;

/// The sizes the code may have when it isn't automatic, in pixels.
pub const CODE_SIZES: std::ops::RangeInclusive<f32> = 8. ..=32.;

/// How tall the rows are.
pub fn density(cx: &App) -> Density {
    cx.try_global::<Settings>()
        .map(|settings| settings.appearance.density)
        .unwrap_or_default()
}

/// The size of the strips' icons.
pub fn icon_size(cx: &App) -> f32 {
    cx.try_global::<Settings>()
        .map_or(ICON_SIZE, |settings| settings.appearance.icon_size)
}

/// The landscapes behind the start page and the empty screens.
pub fn landscape(cx: &App) -> LandscapeSettings {
    cx.try_global::<Settings>()
        .map(|settings| settings.landscape)
        .unwrap_or_default()
}

/// Changes the landscapes' settings and saves them.
pub fn update_landscape(cx: &mut App, change: impl FnOnce(&mut LandscapeSettings)) {
    let settings = cx.default_global::<Settings>();
    change(&mut settings.landscape);
    save(settings);
}

/// The panels, the strips and the status bar.
pub fn panels(cx: &App) -> PanelsSettings {
    cx.try_global::<Settings>()
        .map(|settings| settings.panels.clone())
        .unwrap_or_default()
}

/// Changes the panels' settings and saves them.
pub fn update_panels(cx: &mut App, change: impl FnOnce(&mut PanelsSettings)) {
    let settings = cx.default_global::<Settings>();
    change(&mut settings.panels);
    save(settings);
}

/// Whether the status bar shows the item `id`. The memory and the limits keep the keys they had
/// before 0.10.0 (`memory.status_bar`, `claude.show_limits`).
pub fn status_shown(id: &str, cx: &App) -> bool {
    match id {
        "memory" => memory_in_status_bar(cx),
        "limits" => claude(cx).show_limits,
        _ => cx
            .try_global::<Settings>()
            .is_none_or(|settings| settings.panels.status_shown(id)),
    }
}

/// Turns the status bar's item `id` on or off and saves it.
pub fn set_status_shown(id: &str, shown: bool, cx: &mut App) {
    let settings = cx.default_global::<Settings>();
    match id {
        "memory" => settings.memory_in_status_bar = shown,
        "limits" => settings.claude.show_limits = shown,
        _ => {
            settings.panels.status.insert(id.to_string(), shown);
        }
    }
    save(settings);
}
