use serde::{Deserialize, Serialize};

use crate::api::RunId;
use crate::model::{FlowId, NodeId};

/// Summary of an approval card awaiting the user's decision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApprovalSummary {
    pub approval_id: String,
    pub run_id: RunId,
    pub flow_id: FlowId,
    pub node_id: NodeId,
    pub title: String,
    pub channel: String,
    pub target: Option<String>,
    pub draft_text: String,
    pub allow_edit: bool,
    pub reason: String,
    pub created_at_unix: u64,
    /// Optional expiration timestamp; expired approvals are swept to avoid firing stale replies.
    #[serde(default)]
    pub expires_at_unix: Option<u64>,
    pub agent_id: Option<String>,
    /// True when the run was tainted by foreign text authored by another person.
    #[serde(default)]
    pub tainted: bool,
    /// A private run's approval (plugin API 0.9): never in the Pulse, the counts, notifications
    /// or remote watchers — Flux delivers it to [`ApprovalSummary::plugin_id`].
    #[serde(default)]
    pub private: bool,
    /// The plugin the approval belongs to: an action block's plugin, otherwise the trigger's.
    #[serde(default)]
    pub plugin_id: Option<String>,
}
