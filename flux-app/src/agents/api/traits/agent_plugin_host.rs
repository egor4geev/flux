use gpui::App;

use crate::agents::api::{PluginSessionAction, SessionToolHost};

/// Window-level contract between coding agents and the plugin system.
pub trait AgentPluginHost {
    /// Creates the per-session plugin tool router for a new or resumed agent session.
    fn create_session_tools(&self) -> Box<dyn SessionToolHost>;

    /// Identifies the window's plugin store for remote-work session listings.
    fn window_id(&self, cx: &App) -> Option<u64>;

    /// Lists localized session actions contributed by running plugins in this window.
    fn console_actions(&self, cx: &App) -> Vec<PluginSessionAction>;
}
