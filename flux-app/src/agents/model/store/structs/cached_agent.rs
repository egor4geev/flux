use std::path::PathBuf;

use flux_agent::{EffortOption, ModeOption, ModelOption, RateLimits, SlashCommand};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(in crate::agents::model::store) struct CachedAgent {
    #[serde(default)]
    pub(in crate::agents::model::store) configured_path: Option<PathBuf>,
    pub(in crate::agents::model::store) executable: PathBuf,
    pub(in crate::agents::model::store) version: String,
    #[serde(default)]
    pub(in crate::agents::model::store) account: Option<String>,
    #[serde(default)]
    pub(in crate::agents::model::store) tier: Option<String>,
    #[serde(default)]
    pub(in crate::agents::model::store) models: Vec<ModelOption>,
    #[serde(default)]
    pub(in crate::agents::model::store) modes: Vec<ModeOption>,
    #[serde(default)]
    pub(in crate::agents::model::store) efforts: Vec<EffortOption>,
    #[serde(default)]
    pub(in crate::agents::model::store) commands: Vec<SlashCommand>,
    #[serde(default)]
    pub(in crate::agents::model::store) default_model: Option<String>,
    #[serde(default)]
    pub(in crate::agents::model::store) limits: Option<RateLimits>,
}
