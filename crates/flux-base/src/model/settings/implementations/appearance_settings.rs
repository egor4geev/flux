use crate::model::settings::{AppearanceSettings, Density, ICON_SIZE, LanguageChoice, UiStyle};

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: None,
            sync_with_os: false,
            light_theme: None,
            dark_theme: None,
            icon_theme: None,
            language: LanguageChoice::default(),
            ui_style: UiStyle::default(),
            ui_scale: 1.,
            density: Density::default(),
            icon_size: ICON_SIZE,
            code_font: None,
            code_size: None,
            animations: true,
        }
    }
}
