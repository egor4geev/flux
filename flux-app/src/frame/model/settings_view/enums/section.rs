use gpui::SharedString;

/// A page of Settings: what the sidebar, the links and the scenarios call it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Section {
    /// The theme, the accent, the colors of the code (stage 8.3).
    Appearance,
    /// The landscapes behind the start page and the empty screens (release 0.10.0).
    Landscape,
    /// The scale, the density, the fonts, the look of the panels (part 10.4), the file icons.
    Interface,
    /// What a project opens with, the tools' places, the status bar (release 0.10.0).
    Panels,
    /// How projects open (part 10.1), the language.
    System,
    Notifications,
    /// All the coding agents: which is the default, what they share.
    Agents,
    /// One agent, by its id: its account, executable, model, country check.
    Agent(SharedString),
    /// The sites agents' boards may open (release 0.12.0).
    Boards,
    /// Soft wraps (part 10.5).
    Editor,
    LanguageServers,
    VersionControl,
    /// The plugin manager.
    Plugins,
    /// A plugin's settings, by its id: listed under Plugins while the plugin is on.
    Plugin(SharedString),
    /// Updates of Flux (part 10.8).
    Updates,
    About,
    /// The memory report (release 0.9.0).
    Memory,
    /// The checks of the environment and the facts for a bug report (release 0.10.0).
    Diagnostics,
}
