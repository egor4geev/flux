use std::path::Path;

use gpui::{App, Entity, WeakEntity};

use crate::agents::session::ClaudeSession;
use crate::base::notifications::Notification;
use crate::plugins::PluginStore;

/// Window hooks installed by `workspace` for the automation service.
#[derive(Clone, Copy)]
pub struct FlowWorkspaceHost {
    /// Returns the `PluginStore` of the window whose root equals `cwd` (falling back to the
    /// active or first open window).
    pub plugin_store_for_cwd: fn(&Path, &App) -> Option<WeakEntity<PluginStore>>,
    /// Returns every open project window's `PluginStore`.
    pub plugin_stores: fn(&App) -> Vec<Entity<PluginStore>>,
    /// Opens a flow agent step's session in an editor tab of the active (or first) window.
    pub open_session_tab: fn(Entity<ClaudeSession>, &mut App),
    /// Delivers a flow notification to the active (or first) project window.
    pub notify: fn(Notification, &mut App),
}
