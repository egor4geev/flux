use serde::Deserialize;

use crate::api::ProjectAccess;
use crate::model::manifest::FolderPermission;

#[derive(Default, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(in crate::model::manifest) struct RawPermissions {
    #[serde(default)]
    pub(in crate::model::manifest) project: ProjectAccess,
    #[serde(default)]
    pub(in crate::model::manifest) network: Vec<String>,
    #[serde(default)]
    pub(in crate::model::manifest) server: bool,
    #[serde(default)]
    pub(in crate::model::manifest) processes: Vec<String>,
    #[serde(default)]
    pub(in crate::model::manifest) terminal: bool,
    #[serde(default)]
    pub(in crate::model::manifest) folders: Vec<FolderPermission>,
    #[serde(default)]
    pub(in crate::model::manifest) claude: bool,
    /// API 0.7 (preferred over `claude`).
    #[serde(default)]
    pub(in crate::model::manifest) agent: bool,
    /// API 0.6.
    #[serde(default)]
    pub(in crate::model::manifest) claude_remote: bool,
    /// API 0.7 (preferred over `claude-remote`).
    #[serde(default)]
    pub(in crate::model::manifest) agent_remote: bool,
    /// API 0.6.
    #[serde(default)]
    pub(in crate::model::manifest) tasks: bool,
    /// API 0.8.
    #[serde(default)]
    pub(in crate::model::manifest) automations: bool,
}
