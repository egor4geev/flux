use serde::{Deserialize, Serialize};

/// Maps a payload field (e.g. Tracker queue or tag) to a project in a [`ProjectGroup`].
///
/// [`ProjectGroup`]: crate::ProjectGroup
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectRouteRule {
    /// Dot-separated field path inside the trigger payload (e.g. `"task.queue"`, `"task.tags"`).
    pub field: String,
    /// Value to match (equals string or contained in JSON array of strings).
    pub equals: String,
    pub project_id: String,
}
