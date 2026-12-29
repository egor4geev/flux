use super::super::{ConcurrentAgentsBucket, CustomPluginsBucket, ProjectFilesBucket};

/// Partial update to the runtime telemetry environment portrait.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnvironmentUpdate {
    pub has_claude_cli: Option<bool>,
    pub has_codex_cli: Option<bool>,
    pub has_agy_cli: Option<bool>,
    pub official_plugins: Option<Vec<String>>,
    pub custom_plugins_bucket: Option<CustomPluginsBucket>,
    pub uses_proxy: Option<bool>,
    pub project_files_bucket: Option<ProjectFilesBucket>,
    pub concurrent_agents_max: Option<ConcurrentAgentsBucket>,
}
