use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::event::RunId;
use crate::model::{EdgeId, NodeId, WorkKind};
use crate::security::RunSecurityContext;

/// Saved mid-run execution state when a workflow pauses after already running earlier nodes.
/// Resuming continues directly from `resume_nodes` instead of replaying from the trigger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PausedCheckpoint {
    pub run_id: RunId,
    /// Nodes still to execute (starts with the paused node itself, followed by any pending sibling
    /// fan-out nodes from the DAG queue).
    pub resume_nodes: Vec<NodeId>,
    pub context_key: String,
    pub work_kind: WorkKind,
    pub selected_agent: Option<String>,
    pub security: RunSecurityContext,
    pub variables: Value,
    pub path: Vec<NodeId>,
    pub edges: Vec<EdgeId>,
    pub step_durations_ms: Vec<(NodeId, u64)>,
    pub started_at_unix: u64,
    pub did_send_action: bool,
    /// True once at least one external/agent step ran before the pause (so re-running from the
    /// trigger would duplicate work or side effects).
    pub has_prior_steps: bool,
    /// Active project/worktree directory resolved before the pause (preserved across resume).
    #[serde(default)]
    pub resolved_project: Option<PathBuf>,
    /// Temporary worktrees `(repo_root, worktree_path, cleanup_on_finish)` created earlier in this run.
    #[serde(default)]
    pub active_worktrees: Vec<(PathBuf, PathBuf, bool)>,
    /// True once an executed step in this run read or wrote a target in `flow.private_targets`.
    #[serde(default)]
    pub touched_private_target: bool,
}
