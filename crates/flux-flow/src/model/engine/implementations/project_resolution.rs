//! The project folder a run works in: the flow's project or the matching project of its group.

use std::path::PathBuf;

use serde_json::Value;

use crate::model::{FlowScope, ProjectGroup};

pub(in crate::model::engine) fn resolve_flow_project(
    scope: &FlowScope,
    groups: &[ProjectGroup],
    payload: &Value,
    node_override: Option<&str>,
) -> Option<PathBuf> {
    match scope {
        FlowScope::Global => None,
        FlowScope::Project { path, .. } => Some(path.clone()),
        FlowScope::ProjectGroup { group_id } => groups
            .iter()
            .find(|g| &g.id == group_id)
            .and_then(|g| g.resolve(payload, node_override))
            .map(|p| p.path.clone()),
    }
}
