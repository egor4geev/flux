use flux_plugin::manifest::ToolWindowLocation;
use gpui::{Entity, SharedString};

use crate::api::ToolKey;
use crate::view::PluginView;

/// A plugin's tool window.
pub struct ToolWindow {
    pub key: ToolKey,
    pub plugin: SharedString,
    pub id: SharedString,
    /// In the interface language.
    pub title: SharedString,
    /// The icon's asset path ([`crate::base::icons::plugin_asset`]); none — the default icon.
    pub icon: Option<SharedString>,
    /// The island on the right (a launchpad icon), a tab among the editor's (API 0.3), or the
    /// island on the left (API 0.5).
    pub location: ToolWindowLocation,
    /// The size a large window asks for (API 0.12), in points.
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// The window opens a tab per key (`tabs = true`, API 0.5): a kind of tab, never shown
    /// itself — its tabs are windows of their own ([`Self::tab_of`]).
    pub tabs: bool,
    /// A tab of a window with tabs (API 0.5): that window's id; `id` is `<window>/<key>`. It
    /// lives while its tab is open.
    pub tab_of: Option<SharedString>,
    /// The plugin's mark (`ui.set-badge`, API 0.5): a count on the launchpad icon, a dot on a
    /// tab. Gone when the plugin stops.
    pub badge: Option<SharedString>,
    pub view: Entity<PluginView>,
}
