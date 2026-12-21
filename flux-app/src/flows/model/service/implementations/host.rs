use std::path::Path;
use std::sync::OnceLock;

use gpui::{App, Entity, WeakEntity};

use crate::agents::session::ClaudeSession;
use crate::base::notifications::Notification;
use crate::flows::api::FlowWorkspaceHost;
use crate::plugins::PluginStore;

static HOST: OnceLock<FlowWorkspaceHost> = OnceLock::new();

/// Installs the workspace window hooks used by the automation service.
pub(crate) fn register_host(host: FlowWorkspaceHost) {
    let _ = HOST.set(host);
}

pub(in crate::flows::model::service) fn plugin_store_for_cwd(
    cwd: &Path,
    cx: &App,
) -> Option<WeakEntity<PluginStore>> {
    HOST.get()
        .and_then(|host| (host.plugin_store_for_cwd)(cwd, cx))
}

pub(in crate::flows::model::service) fn plugin_stores(cx: &App) -> Vec<Entity<PluginStore>> {
    HOST.get()
        .map_or_else(Vec::new, |host| (host.plugin_stores)(cx))
}

pub(in crate::flows::model::service) fn open_session_tab_in_window(
    session: Entity<ClaudeSession>,
    cx: &mut App,
) {
    if let Some(host) = HOST.get() {
        (host.open_session_tab)(session, cx);
    }
}

pub(in crate::flows::model::service) fn notify_window(notification: Notification, cx: &mut App) {
    if let Some(host) = HOST.get() {
        (host.notify)(notification, cx);
    }
}
