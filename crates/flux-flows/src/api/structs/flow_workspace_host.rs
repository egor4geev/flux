use std::path::Path;

use gpui::{App, Entity, WeakEntity};

use flux_agents::session::AgentSession;
use flux_base::notifications::Notification;
use flux_plugins::PluginStore;

/// Window hooks installed by `workspace` for the automation service.
#[derive(Clone, Copy)]
pub struct FlowWorkspaceHost {
    /// Returns the `PluginStore` of the window whose root equals `cwd` (falling back to the
    /// active or first open window).
    pub plugin_store_for_cwd: fn(&Path, &App) -> Option<WeakEntity<PluginStore>>,
    /// Returns every open project window's `PluginStore`.
    pub plugin_stores: fn(&App) -> Vec<Entity<PluginStore>>,
    /// Opens a flow agent step's session in an editor tab of the active (or first) window.
    pub open_session_tab: fn(Entity<AgentSession>, &mut App),
    /// Delivers a flow notification to the active (or first) project window. `true` — the
    /// Automations window says it itself: with the window in front, no card over it.
    pub notify: fn(Notification, bool, &mut App),
}
