use crate::plugins::actions::RunCommand;

/// A plugin's command for the palette.
pub struct PaletteCommand {
    pub action: RunCommand,
    /// The chip: the manifest's category or the plugin's name, translated.
    pub category: String,
    /// Translated.
    pub title: String,
    /// The plugin grayed it out (`commands.set-enabled`).
    pub enabled: bool,
}
