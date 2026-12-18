use serde::{Deserialize, Serialize};

use crate::api::implementations::run_log_entry::is_false;
use crate::api::{AgentStepSession, RunId, RunStatus};
use crate::model::{EdgeId, FlowId, NodeId};

/// One sanitized entry in `flow-runs.jsonl` (14-day retention, <= 200-char summary, zero plaintext
/// correspondence).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunLogEntry {
    pub run_id: RunId,
    pub flow_id: FlowId,
    pub event_id: String,
    pub started_at_unix: u64,
    pub finished_at_unix: u64,
    pub status: RunStatus,
    pub path: Vec<NodeId>,
    pub edges: Vec<EdgeId>,
    pub step_durations_ms: Vec<(NodeId, u64)>,
    /// Safe summary (<= 200 chars, no chat or comment body text).
    pub summary: String,
    /// Agent that ran during this flow run, if any (for "Chat ↗" inspection).
    #[serde(default)]
    pub agent_id: Option<String>,
    /// Agent session ID produced during this flow run, if any (for "Chat ↗" inspection).
    #[serde(default)]
    pub session_id: Option<String>,
    /// Every agent step of the run in path order, so each node opens its own session ("Chat ↗").
    /// Ids and paths only; entries written before it existed load with none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agent_steps: Vec<AgentStepSession>,
    /// A private run (plugin API 0.9): its label and status only, no sessions, a generic summary.
    #[serde(default, skip_serializing_if = "is_false")]
    pub private: bool,
}
