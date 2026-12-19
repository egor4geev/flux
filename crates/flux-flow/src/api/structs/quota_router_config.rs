use serde::{Deserialize, Serialize};

use crate::api::implementations::defaults::default_ok_port;
use crate::api::{PausePolicy, WorkKind};
use crate::model::{AgentCandidate, QuotaRouteBranch};

/// "Limits and country" router node (`QuotaRouter`).
/// Picks the first enabled, ready, region-allowed agent whose quota stays above reserve.
/// If none is available, pauses the run according to `pause_policy` and emits `"pause"` if wired.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuotaRouterConfig {
    /// Priority-ordered candidate agents.
    pub agents: Vec<AgentCandidate>,
    /// Default work kind when no matching entry in `routes` overrides it.
    #[serde(default)]
    pub work_kind: WorkKind,
    /// Whether this branch requires creating a git worktree (triggers the free disk space check).
    #[serde(default)]
    pub requires_worktree: bool,
    /// Hold the system awake via `app/power.rs` while this flow is enabled.
    #[serde(default)]
    pub keep_awake: bool,
    /// Pause queue policy override when this router cannot run immediately (`None` inherits trigger).
    #[serde(default)]
    pub pause_policy: Option<PausePolicy>,
    /// Default output port when an agent is selected (default `"ok"`).
    #[serde(default = "default_ok_port")]
    pub ok_port: String,
    /// Optional per-trigger port/work-kind routing (for multi-trigger flows like Autopilot).
    #[serde(default)]
    pub routes: Vec<QuotaRouteBranch>,
}
