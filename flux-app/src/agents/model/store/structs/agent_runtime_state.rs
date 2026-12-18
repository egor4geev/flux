use flux_agent::{EffortOption, ModeOption, ModelOption, SlashCommand};

use crate::agents::model::store::CliState;

/// Runtime probe state cached per registered agent in [`ClaudeStore`](crate::agents::ClaudeStore).
#[derive(Debug, Clone)]
pub struct AgentRuntimeState {
    pub cli: CliState,
    pub tier: Option<String>,
    pub models: Vec<ModelOption>,
    pub modes: Vec<ModeOption>,
    pub efforts: Vec<EffortOption>,
    /// The slash commands and skills the agent's last session or catalog listed: a draft's `/`
    /// menu before its process starts (no probe lists them).
    pub commands: Vec<SlashCommand>,
    /// The agent's own default model reported by its last fresh session (e.g. Gemini's
    /// `currentModelId` from `session/new`), so drafts show the active model and its effort chip
    /// even when Settings → Agents leaves the model on default.
    pub default_model: Option<String>,
}
