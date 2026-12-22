use serde::{Deserialize, Serialize};

use crate::api::ProjectEntry;
use crate::model::graph::ProjectRouteRule;

/// A named group of repositories with routing rules (stored in `project-groups.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectGroup {
    pub id: String,
    pub name: String,
    pub projects: Vec<ProjectEntry>,
    #[serde(default)]
    pub rules: Vec<ProjectRouteRule>,
    /// Fallback project ID when no rule matches.
    #[serde(default)]
    pub default_project: Option<String>,
}
