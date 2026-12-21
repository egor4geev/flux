use std::path::PathBuf;

use gpui::{App, Entity};

use crate::agents::ClaudeStore;

/// Window and recent-project hooks installed by the application for the remote-work hub.
#[derive(Clone, Copy)]
pub struct HubHost {
    /// Project roots currently open in workspace windows.
    pub open_project_roots: fn(&App) -> Vec<PathBuf>,
    /// Recent project directories stored on disk.
    pub recent_projects: fn() -> Vec<PathBuf>,
    /// Finds the window for `root` (or opens one in the background) and returns its agent store.
    pub open_project_store: fn(PathBuf, &mut App) -> Option<Entity<ClaudeStore>>,
    /// Opens Settings → Agents in the active (or first) project window.
    pub open_agent_settings: fn(&mut App),
    /// Notifies running plugin services and window plugin stores that the enabled agents changed.
    pub broadcast_agents_changed: fn(&mut App),
}
