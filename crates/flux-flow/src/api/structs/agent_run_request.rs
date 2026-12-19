use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use flux_agent::AgentId;

use crate::api::{MediaAttachment, RunId};
use crate::model::{FlowId, NodeId};
use crate::security::EffectiveAgentPolicy;

/// Request passed to [`AgentRunner::run`] to execute an `Agent` workflow node.
///
/// [`AgentRunner::run`]: crate::AgentRunner::run
#[derive(Debug, Clone)]
pub struct AgentRunRequest {
    pub run_id: RunId,
    pub flow_id: FlowId,
    pub node_id: NodeId,
    pub agent_id: AgentId,
    /// Optional existing session ID to resume (when `reuse_session` is enabled).
    pub resume_session_id: Option<String>,
    /// Project root directory (or `None` for global chat workflows).
    pub project_path: Option<PathBuf>,
    /// Rendered prompt text.
    pub prompt: String,
    /// Flux-enforced sandbox & permission policy (foreign-text rules already applied).
    pub policy: EffectiveAgentPolicy,
    /// Whether the flow has full autonomy confirmed (needed when evaluating in-session write tools).
    pub flow_full_autonomy_confirmed: bool,
    pub max_turns: u32,
    pub timeout: Duration,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// Named output branches the agent may choose from (e.g. `["reply", "ignore"]`).
    pub branches: Vec<String>,
    /// Cooperative cancellation flag set on kill switch or shutdown.
    pub cancel: Arc<AtomicBool>,
    /// A private run's step (plugin API 0.9): a fresh session that saves nothing to disk, shut
    /// down when the step ends and never offered as the run's chat; an agent that can't run
    /// without saving its conversation fails the step.
    pub private: bool,
    /// Ephemeral RAM-only image attachments from the triggering event (plugin API 0.10).
    pub attachments: Vec<MediaAttachment>,
}
