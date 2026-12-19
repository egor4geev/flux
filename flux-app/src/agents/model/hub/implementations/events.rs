use std::time::Duration;

use gpui::App;

use crate::agents;
use crate::agents::model::hub::global;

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
