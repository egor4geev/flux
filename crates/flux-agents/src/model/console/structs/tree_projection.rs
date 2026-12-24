use crate::model::console::{AggregateStatus, ProjectedRow};

/// Projected console rows built from [`AgentStore`](crate::AgentStore).
#[derive(Clone)]
pub(crate) struct TreeProjection {
    pub(crate) rows: Vec<ProjectedRow>,
    pub(crate) has_any_folders: bool,
    /// The active sessions in no folder.
    pub(crate) now_count: usize,
    pub(crate) now_aggregate: AggregateStatus,
}
