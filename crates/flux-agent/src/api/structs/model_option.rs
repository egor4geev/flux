use crate::EffortOption;

/// A model offered by an agent.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ModelOption {
    /// Wire identifier (`"opus"`, `"gemini-4-neon"`, …).
    pub id: String,
    pub display_name: String,
    pub description: String,
    /// Concrete resolved model ID when `id` is an alias (e.g. `"default"` -> `"claude-opus-5-5"`).
    pub resolved: Option<String>,
    /// Supported effort levels; empty means the model has no separate effort selector.
    pub efforts: Vec<EffortOption>,
    /// Listed by the agent but currently unavailable.
    pub disabled: bool,
    pub supports_auto_mode: bool,
}
