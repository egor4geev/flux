use gpui::SharedString;

/// Settings page targeted by [`crate::actions::OpenSettingsSection`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsSection {
    /// Editor and Terminal.
    Editor,
    LanguageServers,
    Agents,
    Plugins,
    Plugin(SharedString),
}
