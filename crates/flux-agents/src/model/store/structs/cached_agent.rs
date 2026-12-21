use std::path::PathBuf;

use flux_agent::{EffortOption, ModeOption, ModelOption, RateLimits, SlashCommand};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct CachedAgent {
    #[serde(default)]
    pub(crate) configured_path: Option<PathBuf>,
    pub(crate) executable: PathBuf,
    pub(in crate::model::store) version: String,
    #[serde(default)]
    pub(in crate::model::store) account: Option<String>,
    #[serde(default)]
    pub(in crate::model::store) tier: Option<String>,
    #[serde(default)]
    pub(in crate::model::store) models: Vec<ModelOption>,
    #[serde(default)]
    pub(in crate::model::store) modes: Vec<ModeOption>,
    #[serde(default)]
    pub(in crate::model::store) efforts: Vec<EffortOption>,
    #[serde(default)]
    pub(in crate::model::store) commands: Vec<SlashCommand>,
    #[serde(default)]
    pub(in crate::model::store) default_model: Option<String>,
    #[serde(default)]
    pub(crate) limits: Option<RateLimits>,
}
