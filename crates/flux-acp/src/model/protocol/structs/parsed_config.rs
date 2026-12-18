use flux_agent::{EffortOption, ModeOption, ModelOption};

/// Parsed configuration options from `session/new`, `session/load`, `session/resume`,
/// `session/set_config_option`, or `config_option_update`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedConfig {
    pub models: Vec<ModelOption>,
    pub modes: Vec<ModeOption>,
    pub efforts: Vec<EffortOption>,
    pub current_model: Option<String>,
    pub current_mode: Option<String>,
    pub current_effort: Option<String>,
}
