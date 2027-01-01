//! What the agents run and debug in the window, for the console: the window knows, the store keeps it
//! by the sessions.

use gpui::{Context, EntityId};

use crate::api::{AgentStoreEvent, LiveRun};
use crate::model::store::AgentStore;

impl AgentStore {
    /// What the agent of a session runs in the window now, the oldest first.
    pub fn live_runs(&self, session: EntityId) -> &[LiveRun] {
        self.live_runs.get(&session).map_or(&[], Vec::as_slice)
    }

    /// All that the agents run now, by their sessions; told again without a change, nothing happens.
    pub fn set_live_runs(&mut self, runs: Vec<(EntityId, LiveRun)>, cx: &mut Context<Self>) {
        let mut now = std::collections::HashMap::<EntityId, Vec<LiveRun>>::new();
        for (session, run) in runs {
            now.entry(session).or_default().push(run);
        }
        if self.live_runs != now {
            self.live_runs = now;
            cx.emit(AgentStoreEvent::Changed);
            cx.notify();
        }
    }
}
