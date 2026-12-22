use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use flux_agent::AgentId;
use serde_json::Value;

use crate::event::{
    ApprovalSummary, DryRunOptions, PauseReason, RunId, StepIoRecord, TriggerEvent,
};
use crate::model::{EdgeId, Flow, NodeId, ProjectGroup, TriggerConfig, WorkKind};
use crate::security::RunSecurityContext;

pub(in crate::model::engine) struct RunExecution {
    pub(in crate::model::engine) run_id: RunId,
    pub(in crate::model::engine) flow: Flow,
    pub(in crate::model::engine) project_groups: Vec<ProjectGroup>,
    pub(in crate::model::engine) event: TriggerEvent,
    pub(in crate::model::engine) trigger_node_id: NodeId,
    pub(in crate::model::engine) trigger_cfg: TriggerConfig,
    pub(in crate::model::engine) context_key: String,
    pub(in crate::model::engine) work_kind: WorkKind,
    pub(in crate::model::engine) selected_agent: Option<AgentId>,
    pub(in crate::model::engine) selected_agent_reserve_5h: Option<u8>,
    pub(in crate::model::engine) resolved_project: Option<PathBuf>,
    pub(in crate::model::engine) active_worktrees: Vec<(PathBuf, PathBuf, bool)>,
    pub(in crate::model::engine) security: RunSecurityContext,
    pub(in crate::model::engine) variables: Value,
    pub(in crate::model::engine) started_at_unix: u64,
    pub(in crate::model::engine) path: Vec<NodeId>,
    pub(in crate::model::engine) edges: Vec<EdgeId>,
    pub(in crate::model::engine) step_durations_ms: Vec<(NodeId, u64)>,
    pub(in crate::model::engine) steps_io: Vec<StepIoRecord>,
    pub(in crate::model::engine) simulated_approvals: Vec<ApprovalSummary>,
    pub(in crate::model::engine) pause_reason: Option<PauseReason>,
    pub(in crate::model::engine) paused_at_nodes: Vec<NodeId>,
    pub(in crate::model::engine) did_send_action: bool,
    pub(in crate::model::engine) has_prior_steps: bool,
    pub(in crate::model::engine) is_drained: bool,
    /// Started by hand from the pause queue («Выполнить сейчас»): the soft limits — quiet hours,
    /// cooldown, streak, quota reserve, battery, heat below critical, disk, run caps — don't stop
    /// it. The country check, a missing agent, an exhausted quota and the kill switch still do.
    pub(in crate::model::engine) forced: bool,
    pub(in crate::model::engine) pause_notified: bool,
    pub(in crate::model::engine) dry_run: bool,
    pub(in crate::model::engine) dry_run_options: DryRunOptions,
    pub(in crate::model::engine) cancel: Arc<AtomicBool>,
    /// A private run (plugin API 0.9): its event is private or its flow is ([`is_private_run`]).
    pub(in crate::model::engine) private: bool,
    /// True once an executed step in this run read or wrote a target in `flow.private_targets`.
    pub(in crate::model::engine) touched_private_target: bool,
}
