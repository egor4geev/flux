use crate::flows::model::ai_builder::ModelChoice;

/// What one enabled agent offers for an Agent block's `model`/`effort` (its probe cache).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AgentModelChoices {
    pub agent_id: String,
    pub models: Vec<ModelChoice>,
    /// The agent's effort ids when no model is chosen.
    pub efforts: Vec<String>,
}
