use gpui::SharedString;

/// Settings page targeted by [`crate::actions::OpenSettingsSection`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsSection {
    LanguageServers,
    Agents,
    Plugins,
    Plugin(SharedString),
}
