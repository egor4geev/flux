use std::path::Path;
use std::sync::OnceLock;

use gpui::{App, Entity, WeakEntity};

use crate::api::FlowWorkspaceHost;
use flux_agents::session::AgentSession;
use flux_base::notifications::Notification;
use flux_plugins::PluginStore;

static HOST: OnceLock<FlowWorkspaceHost> = OnceLock::new();

/// Installs the workspace window hooks used by the automation service.
pub fn register_host(host: FlowWorkspaceHost) {
    let _ = HOST.set(host);
}

pub(in crate::model::service) fn plugin_store_for_cwd(
    cwd: &Path,
    cx: &App,
) -> Option<WeakEntity<PluginStore>> {
    HOST.get()
        .and_then(|host| (host.plugin_store_for_cwd)(cwd, cx))
}

pub(in crate::model::service) fn plugin_stores(cx: &App) -> Vec<Entity<PluginStore>> {
    HOST.get()
        .map_or_else(Vec::new, |host| (host.plugin_stores)(cx))
}

pub(in crate::model::service) fn open_session_tab_in_window(
    session: Entity<AgentSession>,
    cx: &mut App,
) {
    if let Some(host) = HOST.get() {
        (host.open_session_tab)(session, cx);
    }
}

pub(in crate::model::service) fn notify_window(
    notification: Notification,
    shown_in_view: bool,
    cx: &mut App,
) {
    if let Some(host) = HOST.get() {
        (host.notify)(notification, shown_in_view, cx);
    }
}
