use std::time::Duration;

use flux_agent::{Session, Status};

/// How often the line of what Claude does is redrawn while it works (its clock).
pub(in crate::agents::ui::chat) const TICK: Duration = Duration::from_secs(1);

/// The redraw comes this long after the clock's second turns, so it shows the new second.
const TICK_SLACK: Duration = Duration::from_millis(15);

/// Until the clock under the conversation turns to its next second (it counts from the moment
/// Claude started working, not from the chat's last redraw).
pub(in crate::agents::ui::chat) fn next_tick(status: &Status) -> Duration {
    match status {
        Status::Working { since, .. } => {
            let into_second = Duration::from_nanos(since.elapsed().subsec_nanos().into());
            TICK - into_second + TICK_SLACK
        }
        _ => TICK,
    }
}

/// What the cards need of the session: everything but the conversation. Copying a long
/// conversation (tool results hold whole files) on every frame would be too slow.
pub(in crate::agents::ui::chat) fn without_entries(model: &Session) -> Session {
    let mut light = Session::new(model.info.agent_id.clone(), model.info.cwd.clone());
    light.info = model.info.clone();
    light.status = model.status.clone();
    light.pending = model.pending.clone();
    light.tasks = model.tasks.clone();
    light.background = model.background.clone();
    light.limits = model.limits.clone();
    light.context = model.context;
    light.cost_usd = model.cost_usd;
    light
}
