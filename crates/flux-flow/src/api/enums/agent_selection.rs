use serde::{Deserialize, Serialize};

/// How an [`AgentNodeConfig`] chooses which agent factory runs it.
///
/// [`AgentNodeConfig`]: crate::AgentNodeConfig
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentSelection {
    /// Use the agent selected by an upstream `QuotaRouter` (or Flux's default agent if none ran).
    #[default]
    FromRouter,
    /// Pin a specific agent ID (`"claude"`, `"gemini"`, …).
    Specific { agent_id: String },
}
