use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Which project(s) a workflow binds to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FlowScope {
    /// Global chat/notification workflow without a repository.
    #[default]
    Global,
    /// Bound to a single repository on disk.
    Project { project_id: String, path: PathBuf },
    /// Bound to a named group of projects (`project-groups.json`) with rule-based routing.
    ProjectGroup { group_id: String },
}
