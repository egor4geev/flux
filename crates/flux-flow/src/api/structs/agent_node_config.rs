use serde::{Deserialize, Serialize};

use crate::api::implementations::defaults::{
    default_agent_timeout_secs, default_done_port, default_max_turns, default_protected_branches,
    default_true,
};
use crate::api::{AgentSelection, SandboxProfile};

/// Agent session node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentNodeConfig {
    #[serde(default)]
    pub agent: AgentSelection,
    #[serde(default)]
    pub sandbox: SandboxProfile,
    /// Whether this node is allowed to `git push` (never allowed autonomously on foreign text or
    /// to protected branches).
    #[serde(default)]
    pub allow_git_push: bool,
    /// Branches that autonomous push must never target.
    #[serde(default = "default_protected_branches")]
    pub protected_branches: Vec<String>,
    /// Optional project ID override when the flow scope is a [`FlowScope::ProjectGroup`].
    ///
    /// [`FlowScope::ProjectGroup`]: crate::FlowScope::ProjectGroup
    #[serde(default)]
    pub project_override: Option<String>,
    /// Prompt template with `{{variable}}` placeholders.
    pub prompt: String,
    /// Maximum agent turns for this node invocation.
    #[serde(default = "default_max_turns")]
    pub max_turns: u32,
    /// Hard wall-clock timeout in seconds for this node invocation.
    #[serde(default = "default_agent_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub effort: Option<String>,
    /// Reuse a live/resumable session per `(flow, node, context_key)` until idle timeout (10 min).
    #[serde(default = "default_true")]
    pub reuse_session: bool,
    /// Default output port if the agent does not choose a specific branch (default `"done"`).
    #[serde(default = "default_done_port")]
    pub default_port: String,
    /// Named output branches this agent node may pick (e.g. `["reply", "ignore"]`, `["answer", "fix"]`).
    #[serde(default)]
    pub branches: Vec<String>,
}
