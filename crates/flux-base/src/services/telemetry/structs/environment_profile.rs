use super::super::{ConcurrentAgentsBucket, CustomPluginsBucket, ProjectFilesBucket};

/// Non-identifying portrait of installed CLI tools, official catalog plugins, and project scale.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvironmentProfile {
    pub has_claude_cli: bool,
    pub has_codex_cli: bool,
    pub has_agy_cli: bool,
    pub official_plugins: Vec<String>,
    pub custom_plugins_bucket: CustomPluginsBucket,
    pub uses_proxy: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_files_bucket: Option<ProjectFilesBucket>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concurrent_agents_max: Option<ConcurrentAgentsBucket>,
}
