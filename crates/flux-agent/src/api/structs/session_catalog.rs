use crate::{ModelOption, SlashCommand};

/// What a new session offers before its process starts: the models, slash commands and default
/// model a draft's pickers and `/` menu show ([`crate::AgentFactory::session_catalog`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionCatalog {
    pub models: Vec<ModelOption>,
    pub commands: Vec<SlashCommand>,
    /// The agent's own default model (e.g. `currentModelId` from `session/new`), used by drafts
    /// when Settings → Agents leaves the model on default.
    pub default_model: Option<String>,
}
