use crate::base::model::settings::{LanguageChoice, UiStyle};

/// Settings → Appearance (stage 8.3): themes and icons are chosen by name among those the
/// turned-on plugins bring; a name that is gone falls back to the default.
#[derive(Debug, Clone, PartialEq)]
pub struct AppearanceSettings {
    /// The chosen theme; `None` — Flux Night.
    pub theme: Option<String>,
    /// The theme follows macOS: [`AppearanceSettings::light_theme`] or
    /// [`AppearanceSettings::dark_theme`] (Sync with OS, as in JetBrains IDEs).
    pub sync_with_os: bool,
    /// The theme for macOS's light appearance; `None` — Flux Day.
    pub light_theme: Option<String>,
    /// The theme for macOS's dark appearance; `None` — Flux Night.
    pub dark_theme: Option<String>,
    /// The chosen set of file icons; `None` — Flux's own.
    pub icon_theme: Option<String>,
    /// The interface language.
    pub language: LanguageChoice,
    /// The look of the window (part 10.4): islands on glass, or flat panels edge to edge.
    pub ui_style: UiStyle,
    /// The interface scale (part 10.4), 1.0 — 100 %: the whole window, the code included, as Zoom
    /// IDE of JetBrains IDEs (`crate::base::ui_scale`).
    pub ui_scale: f32,
    /// Animations (2026-10-28, `crate::base::motion`): off, things simply appear. macOS's "Reduce
    /// motion" turns them off too.
    pub animations: bool,
}
