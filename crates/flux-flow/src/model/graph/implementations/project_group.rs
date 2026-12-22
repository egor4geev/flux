use serde_json::Value;

use crate::api::ProjectEntry;
use crate::model::graph::ProjectGroup;

impl ProjectGroup {
    /// Resolves a repository path for an event payload, optionally overridden by a node-level
    /// project ID.
    pub fn resolve(
        &self,
        payload: &Value,
        override_project_id: Option<&str>,
    ) -> Option<&ProjectEntry> {
        if let Some(id) = override_project_id
            && let Some(project) = self.projects.iter().find(|p| p.id == id)
        {
            return Some(project);
        }
        for rule in &self.rules {
            if rule.matches(payload)
                && let Some(project) = self.projects.iter().find(|p| p.id == rule.project_id)
            {
                return Some(project);
            }
        }
        if let Some(default_id) = &self.default_project
            && let Some(project) = self.projects.iter().find(|p| &p.id == default_id)
        {
            return Some(project);
        }
        self.projects.first()
    }
}
