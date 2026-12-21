use crate::event::{EventScope, TriggerEvent};
use crate::model::FlowId;
use crate::model::engine::{EngineState, is_private_run};
use crate::storage::PersistedFlowState;

impl EngineState {
    /// The state to write to disk: private runs' approvals, queued events and in-flight markers
    /// stay in memory only (plugin API 0.9), so a private target's work ends when Flux quits.
    pub(in crate::model::engine) fn snapshot_for_save(&mut self) -> (PersistedFlowState, u64) {
        self.generation = self.generation.saturating_add(1);
        let mut snapshot = self.persisted.clone();
        let flows = &self.flows;
        let private = |flow_id: &FlowId, event: &TriggerEvent| {
            flows
                .get(flow_id)
                .is_some_and(|flow| is_private_run(flow, event))
                || event.scope == EventScope::Private
        };
        snapshot.pending_approvals.retain(|p| !p.summary.private);
        snapshot
            .in_flight
            .retain(|run| !private(&run.flow_id, &run.event));
        snapshot
            .paused_queue
            .retain(|item| !private(&item.flow_id, &item.latest_event));
        (snapshot, self.generation)
    }
}
