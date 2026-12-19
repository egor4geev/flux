use crate::api::{DigestReason, PauseReason, RunId};
use crate::model::FlowId;

/// Result of calling [`crate::engine::FlowEngine::ingest_event`] for a single flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IngestOutcome {
    Started(RunId),
    Queued {
        flow_id: FlowId,
        coalesce_key: String,
        coalesced_count: u32,
        reason: PauseReason,
    },
    Digested {
        digest_id: String,
        reason: DigestReason,
    },
    Skipped {
        reason: String,
    },
    DroppedWhilePaused {
        reason: PauseReason,
    },
}
