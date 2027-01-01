use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvironmentProfile {
    pub has_claude_cli: bool,
    pub has_codex_cli: bool,
    pub has_agy_cli: bool,
    pub official_plugins: Vec<String>,
    pub custom_plugins_bucket: crate::api::CustomPluginsBucket,
    pub uses_proxy: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_files_bucket: Option<crate::api::ProjectFilesBucket>,
    pub concurrent_agents_max: crate::api::ConcurrentAgentsMax,
}
