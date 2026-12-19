use crate::plugins::actions::ToggleToolWindow;

/// A plugin's tool window for the palette: «TODO: TODO Window» opens it as its icon does.
pub struct PaletteToolWindow {
    pub action: ToggleToolWindow,
    /// The plugin's name, translated.
    pub category: String,
    /// The window's title, translated.
    pub title: String,
}
