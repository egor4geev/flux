use crate::model::settings::{
    Accent, AppearanceSettings, Density, ICON_SIZE, LanguageChoice, UiStyle,
};

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: None,
            sync_with_os: true,
            light_theme: None,
            dark_theme: None,
            accent: Accent::default(),
            syntax: None,
            icon_theme: None,
            language: LanguageChoice::default(),
            ui_style: UiStyle::default(),
            ui_scale: 1.,
            density: Density::default(),
            icon_size: ICON_SIZE,
            ui_font: None,
            code_font: None,
            code_size: None,
            animations: true,
        }
    }
}
