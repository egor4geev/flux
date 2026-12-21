use std::path::PathBuf;
use std::sync::OnceLock;

use gpui::{App, Entity};

use crate::agents::ClaudeStore;
use crate::agents::api::HubHost;

static HOST: OnceLock<HubHost> = OnceLock::new();

/// Installs the application's window and recent-project hooks for the remote-work hub.
pub(crate) fn register_host(host: HubHost) {
    let _ = HOST.set(host);
}

pub(in crate::agents::model::hub) fn open_project_roots(cx: &App) -> Vec<PathBuf> {
    HOST.get()
        .map_or_else(Vec::new, |host| (host.open_project_roots)(cx))
}

pub(in crate::agents::model::hub) fn recent_projects() -> Vec<PathBuf> {
    HOST.get()
        .map_or_else(Vec::new, |host| (host.recent_projects)())
}

pub(in crate::agents::model::hub) fn open_project_store(
    root: PathBuf,
    cx: &mut App,
) -> Option<Entity<ClaudeStore>> {
    HOST.get()
        .and_then(|host| (host.open_project_store)(root, cx))
}

pub(in crate::agents) fn open_agent_settings(cx: &mut App) {
    if let Some(host) = HOST.get() {
        (host.open_agent_settings)(cx);
    }
}

pub(in crate::agents::model::hub) fn broadcast_agents_changed(cx: &mut App) {
    if let Some(host) = HOST.get() {
        (host.broadcast_agents_changed)(cx);
    }
}
