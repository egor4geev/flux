use gpui::SharedString;

/// Settings page targeted by [`crate::actions::OpenSettingsSection`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsSection {
    /// Editor and Terminal.
    Editor,
    /// The terminal's parameters on that page.
    Terminal,
    LanguageServers,
    Agents,
    Plugins,
    Plugin(SharedString),
}
