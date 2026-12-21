use gpui::SharedString;

/// Who tells: the display of notifications is set per group (Settings → Notifications).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum NotificationGroup {
    #[default]
    General,
    Git,
    LanguageServers,
    Terminal,
    Files,
    Editor,
    /// The plugins themselves: one stopped, a plugin under development rebuilt or reloaded.
    Plugins,
    /// Coding agents: waiting for the user, finished, failed (stage 9).
    Agents,
    /// Visual workflow automations (`flux-flow`, ADR-045).
    Flows,
    /// Updates of Flux (part 10.8): a new version, its download, a restart to finish.
    Updates,
    /// A plugin, by its id.
    Plugin(SharedString),
}
