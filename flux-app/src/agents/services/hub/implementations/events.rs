use std::time::Duration;

use flux_plugin::claude_remote::{self as remote, RemoteEvent};
use gpui::App;

use crate::agents;
use crate::agents::services::hub::global;
#[cfg(feature = "scenario")]
use crate::agents::services::hub::log_event;

/// Triggers a non-blocking background limits probe for `agent_id` if no cached snapshot exists
/// or the latest snapshot is older than `max_age`.
pub(crate) fn refresh_limits_if_stale(agent_id: &str, max_age: Duration, cx: &mut App) {
    if let Some((at, _)) = agents::latest_limits_for(agent_id, cx)
        && at.elapsed() < max_age
    {
        return;
    }
    let Some(hub) = global(cx) else {
        return;
    };
    let (tx, _rx) = std::sync::mpsc::channel();
    hub.update(cx, |hub, cx| hub.fetch_agent_limits(agent_id, tx, cx));
}

/// Posts an event to the plugins that watch (the power's too, [`crate::app::power`]).
pub(crate) fn post(event: RemoteEvent) {
    #[cfg(feature = "scenario")]
    log_event(None, &event);
    remote::broadcast(event);
}

pub(in crate::agents::services::hub) fn post_to(plugin: &str, event: RemoteEvent) {
    #[cfg(feature = "scenario")]
    log_event(Some(plugin), &event);
    remote::send_to(plugin, event);
}
