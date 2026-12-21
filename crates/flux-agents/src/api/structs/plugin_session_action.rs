use gpui::SharedString;

/// A plugin-provided action shown for a session in the agent console (API 0.6 `[[claude-actions]]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginSessionAction {
    /// Localized label with `{agent}` already substituted.
    pub title: SharedString,
    /// Owning plugin ID.
    pub plugin: String,
    /// Action ID from the plugin manifest.
    pub action: String,
}
