use gpui::SharedString;

/// What a plugin is doing.
#[derive(Debug, Clone, PartialEq)]
pub enum PluginStatus {
    /// Turned off by the user.
    Disabled,
    /// Can't run: an API version Flux doesn't have, a missing component.
    Unavailable(SharedString),
    /// Loading, or a plugin under development being built.
    Starting,
    Running,
    /// Stopped by itself: a trap, a limit, a failed start or build.
    Stopped {
        error: SharedString,
        details: SharedString,
    },
}
