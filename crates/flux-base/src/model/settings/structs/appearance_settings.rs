use crate::model::settings::{Accent, Density, LanguageChoice, UiStyle};

/// Settings → Appearance (stage 8.3): themes and icons are chosen by name among those the
/// turned-on plugins bring; a name that is gone falls back to the default.
#[derive(Debug, Clone, PartialEq)]
pub struct AppearanceSettings {
    /// The chosen theme; `None` — Native Dark.
    pub theme: Option<String>,
    /// The theme follows macOS: [`AppearanceSettings::light_theme`] or
    /// [`AppearanceSettings::dark_theme`] (Sync with OS, as in JetBrains IDEs). On in a new profile.
    pub sync_with_os: bool,
    /// The theme for macOS's light appearance; `None` — Native Light.
    pub light_theme: Option<String>,
    /// The theme for macOS's dark appearance; `None` — Native Dark.
    pub dark_theme: Option<String>,
    /// The color of the buttons, the selection and the links (release 0.10.0).
    pub accent: Accent,
    /// Whose colors the code has: a scheme by its name ("Graphite") or "Mono"; `None` — the chosen
    /// theme's own (release 0.10.0). A scheme that is gone, or has no theme for the mode shown,
    /// falls back to it too.
    pub syntax: Option<String>,
    /// The chosen set of file icons; `None` — Flux's own.
    pub icon_theme: Option<String>,
    /// The interface language.
    pub language: LanguageChoice,
    /// The look of the window (part 10.4): islands on glass, or flat panels edge to edge.
    pub ui_style: UiStyle,
    /// The interface scale (part 10.4), 1.0 — 100 %: the whole window, the code included, as Zoom
    /// IDE of JetBrains IDEs (`crate::ui_scale`).
    pub ui_scale: f32,
    /// How tall the rows are: lists, the tree, the code, the tabs (release 0.10.0).
    pub density: Density,
    /// The size of the strips' icons in pixels, within [`ICON_SIZES`]; the buttons around them stay
    /// large enough to click.
    ///
    /// [`ICON_SIZES`]: crate::model::settings::ICON_SIZES
    pub icon_size: f32,
    /// The font of the interface; `None` — the system's (release 0.10.0). A font that is gone falls
    /// back to it too.
    pub ui_font: Option<String>,
    /// The font of the code: the editor, the diffs, the terminal; `None` — the first installed one
    /// Flux knows. A font that is gone falls back to it too.
    pub code_font: Option<String>,
    /// The size of the code in pixels, within [`CODE_SIZES`]; `None` — by the density.
    ///
    /// [`CODE_SIZES`]: crate::model::settings::CODE_SIZES
    pub code_size: Option<f32>,
    /// Animations (2026-10-28, `crate::motion`): off, things simply appear. macOS's "Reduce
    /// motion" turns them off too.
    pub animations: bool,
}
