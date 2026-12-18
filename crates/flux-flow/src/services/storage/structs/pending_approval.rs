use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::event::ApprovalSummary;
use crate::model::{EdgeId, NodeId, WorkKind};
use crate::security::RunSecurityContext;
use crate::services::storage::ApprovalResumePoint;

/// Checkpoint of a run paused while waiting for human approval (persisted inside `flow-state.bin`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingApproval {
    pub summary: ApprovalSummary,
    pub context_key: String,
    pub work_kind: WorkKind,
    pub selected_agent: Option<String>,
    pub security: RunSecurityContext,
    pub variables: Value,
    pub path: Vec<NodeId>,
    pub edges: Vec<EdgeId>,
    pub step_durations_ms: Vec<(NodeId, u64)>,
    pub started_at_unix: u64,
    pub event_id: String,
    pub event_label: String,
    /// Remaining sibling fan-out nodes queued when the run paused for approval.
    #[serde(default)]
    pub pending_nodes: Vec<NodeId>,
    /// Active project/worktree directory resolved before approval pause.
    #[serde(default)]
    pub resolved_project: Option<PathBuf>,
    /// Temporary worktrees `(repo_root, worktree_path, cleanup_on_finish)` kept alive until terminal finish.
    #[serde(default)]
    pub active_worktrees: Vec<(PathBuf, PathBuf, bool)>,
    /// True once an executed step in this run read or wrote a target in `flow.private_targets`.
    #[serde(default)]
    pub touched_private_target: bool,
    pub resume_point: ApprovalResumePoint,
}
