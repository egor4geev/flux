use gpui::SharedString;

/// A section of Settings, listed on the left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Section {
    /// Appearance (stage 8.3), first: its pages are listed under it.
    Theme,
    /// The look of the window and its scale (part 10.4).
    Interface,
    FileIcons,
    Language,
    /// System Settings: how projects open (part 10.1).
    System,
    /// Updates of Flux (part 10.8).
    Updates,
    /// Soft wraps (part 10.5).
    Editor,
    LanguageServers,
    VersionControl,
    Notifications,
    /// The plugin manager.
    Plugins,
    /// A plugin's settings, by its id: listed under Plugins while the plugin is on.
    Plugin(SharedString),
    /// Coding agents: the chat and the CLIs.
    Agents,
    About,
    /// The memory report (release 0.9.0), after About.
    Memory,
}
